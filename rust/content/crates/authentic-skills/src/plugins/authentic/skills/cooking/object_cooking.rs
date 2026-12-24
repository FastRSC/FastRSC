// Translated from fastrsc/content/plugins/authentic/skills/cooking/ObjectCooking.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::scenery_id::SceneryId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::external::item_cooking_def::ItemCookingDef;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifheld;
use fastrsc_content_api::api::plugins::functions::ifinterrupted;
use fastrsc_content_api::api::plugins::functions::ifnearvisnpc;
use fastrsc_content_api::api::plugins::functions::isbatchcomplete;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::startbatch;
use fastrsc_content_api::api::plugins::functions::thinkbubble;
use fastrsc_content_api::api::plugins::functions::updatebatch;
use fastrsc_content_api::api::plugins::triggers::use_loc_trigger::UseLocTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
use fastrsc_content_api::api::util::rsc::formulae;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
use fastrsc_content_api::ext::java::util::arrays;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::custom::minigames::army_of_obscurity::ArmyOfObscurity;

pub struct ObjectCooking {
    me: Weak<ObjectCooking>,
}
impl ObjectCooking {
    pub fn new(cx: &Cx) -> Result<Rc<ObjectCooking>> {
        Ok(Rc::new_cyclic(|me| ObjectCooking { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<ObjectCooking> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn handle_cooking(&self, cx: &Cx, item: Item, player: Player, object: GameObject) -> Result<()> {
        // Tutorial Meat
        if object.get_id(cx)? == SceneryId::RANGE_TUTORIAL_ISLAND.id() {
            if item.get_catalog_id(cx)? == ItemId::RAW_RAT_MEAT.id() {
                thinkbubble(cx, Some(item))?;
                player.play_sound(cx, "cooking")?;
                player.player_server_message(cx, MessageType::QUEST, Some("You cook the meat on the stove..."))?;
                if player.get_cache(cx)?.has_key(cx, Some("tutorial"))?
                    && (player.get_cache(cx)?.get_int(cx, "tutorial")? == 25)
                {
                    player.player_server_message(cx, MessageType::QUEST, Some("You accidentally burn the meat"))?;
                    // The trigger's item is still carried at the plugin's first run (design §2, U178).
                    let _ =
                        player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::RAW_RAT_MEAT.id())?))?;
                    let _ = player
                        .get_carried_items(cx)?
                        .get_inventory(cx)?
                        .add(cx, Some(Item::new(cx, ItemId::BURNTMEAT.id())?))?;
                    delay_none(cx).await?;
                    mes(cx, &["sometimes you will burn food"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["As your cooking level increases this will happen less"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["Now speak to the cooking instructor again"])?;
                    delay(cx, 3).await?;
                    player.get_cache(cx)?.set(cx, "tutorial", 30)?;
                } else if player.get_cache(cx)?.has_key(cx, Some("tutorial"))?
                    && (player.get_cache(cx)?.get_int(cx, "tutorial")? == 30)
                {
                    let cooking_def: Option<ItemCookingDef> = item.get_cooking_def(cx, player.get_world(cx)?)?;
                    player.player_server_message(cx, MessageType::QUEST, Some("The meat is now nicely cooked"))?;
                    mes(cx, &["Now speak to the cooking instructor again"])?;
                    delay(cx, 3).await?;
                    // The meat may be gone by the end of the wait, a deliberate deviation (design §2, U179).
                    if !ifheld(cx, player, ItemId::RAW_RAT_MEAT.id(), 1)? {
                        return Ok(());
                    }
                    player.inc_exp(cx, skill::cooking(cx)?.id(cx)?, nn(&cooking_def)?.get_exp(cx)?, true)?;
                    player.get_cache(cx)?.set(cx, "tutorial", 31)?;
                    let _ =
                        player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::RAW_RAT_MEAT.id())?))?;
                    let _ = player
                        .get_carried_items(cx)?
                        .get_inventory(cx)?
                        .add(cx, Some(Item::new(cx, ItemId::COOKEDMEAT.id())?))?;
                } else {
                    //per-wiki says rest of meats are burned
                    player.player_server_message(cx, MessageType::QUEST, Some("You accidentally burn the meat"))?;
                    // The trigger's item is still carried at the plugin's first run (design §2, U178).
                    let _ =
                        player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::RAW_RAT_MEAT.id())?))?;
                    let _ = player
                        .get_carried_items(cx)?
                        .get_inventory(cx)?
                        .add(cx, Some(Item::new(cx, ItemId::BURNTMEAT.id())?))?;
                }
            } else {
                player.message(cx, Some("Nothing interesting happens"))?;
            }
            return Ok(());
        } else {
            // Raw Oomlie Meat (Always burn)
            if item.get_catalog_id(cx)? == ItemId::RAW_OOMLIE_MEAT.id() {
                if (object.get_id(cx)? == SceneryId::FIRE.id()) || (object.get_id(cx)? == SceneryId::FIREPLACE.id()) {
                    mes(cx, &["You cook the meat on the fire..."])?;
                    delay(cx, 3).await?;
                } else {
                    mes(cx, &["You cook the meat on the stove..."])?;
                    delay(cx, 3).await?;
                }
                delay(cx, 2).await?;
                // The meat may be gone by the end of the wait, a deliberate deviation (design §2, U179).
                if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::RAW_OOMLIE_MEAT.id())?))?
                    == ((-1) as i64)
                {
                    return Ok(());
                }
                give(cx, Some(player), ItemId::BURNTMEAT.id(), 1)?;
                mes(cx, &["This meat is too delicate to cook like this."])?;
                delay(cx, 2).await?;
                mes(cx, &["Perhaps you can wrap something around it to protect it from the heat."])?;
                delay(cx, 2).await?;
            } else {
                // Poison (Hazeel Cult)
                if (((item.get_catalog_id(cx)? == ItemId::POISON.id())
                    && (object.get_id(cx)? == SceneryId::RANGE_CARNILLEAN.id()))
                    && (object.get_x(cx)? == 618))
                    && (object.get_y(cx)? == 3453)
                {
                    if (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::THE_HAZEEL_CULT)? == 3)
                        && player.get_cache(cx)?.has_key(cx, Some("evil_side"))?
                    {
                        mes(cx, &["you poor the poison into the hot pot"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["the poison desolves into the soup"])?;
                        delay(cx, 3).await?;
                        // The poison may be gone by the end of the wait, a deliberate deviation (design §2, U182).
                        if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::POISON.id())?))?
                            == ((-1) as i64)
                        {
                            return Ok(());
                        }
                        player.update_quest_stage(
                            cx,
                            fastrsc_content_api::api::constants::quests::THE_HAZEEL_CULT,
                            4,
                        )?;
                    } else {
                        player.message(cx, Some("nothing interesting happens"))?;
                    }
                } else if item.get_catalog_id(cx)? == ItemId::UNCOOKED_SWAMP_PASTE.id() {
                    self.cook_method(
                        cx,
                        player,
                        ItemId::UNCOOKED_SWAMP_PASTE.id(),
                        ItemId::SWAMP_PASTE.id(),
                        false,
                        arr![
                            "you warm the paste over the fire".to_string(),
                            "it thickens into a sticky goo".to_string(),
                        ],
                    )?;
                } else if item.get_catalog_id(cx)? == ItemId::SEAWEED.id() {
                    // Seaweed (Glass)
                    self.cook_method(
                        cx,
                        player,
                        ItemId::SEAWEED.id(),
                        ItemId::SODA_ASH.id(),
                        true,
                        arr![
                            format!(
                                "You put the seaweed on the {}",
                                fastrsc_java::string::to_lower_case(&nn(
                                    &nn(&object.get_game_object_def(cx)?)?.get_name(cx)?
                                )?)
                            ),
                            "The seaweed burns to ashes".to_string(),
                        ],
                    )?;
                } else if item.get_catalog_id(cx)? == ItemId::COOKEDMEAT.id() {
                    // Cooked meat to get burnt meat
                    if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::WITCHS_POTION)? != (-1) {
                        thinkbubble(cx, Some(item))?;
                        mes(cx, &[self.cooking_on_message(cx, player, item, object, false)?.as_str()])?;
                        delay(cx, 3).await?;
                        // The meat may be gone by the end of the wait, a deliberate deviation (design §2, U179).
                        if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::COOKEDMEAT.id())?))?
                            == ((-1) as i64)
                        {
                            return Ok(());
                        }
                        give(cx, Some(player), ItemId::BURNTMEAT.id(), 1)?;
                        player.player_server_message(cx, MessageType::QUEST, Some("you burn the meat"))?;
                    } else {
                        player.message(cx, Some("Nothing interesting happens"))?;
                    }
                } else if item.get_catalog_id(cx)? == ItemId::NECRONOMICON.id() {
                    ArmyOfObscurity::burn_necronomicon(cx, player).await?;
                    return Ok(());
                } else {
                    let cooking_def: Option<ItemCookingDef> = item.get_cooking_def(cx, player.get_world(cx)?)?;
                    if cooking_def.is_none() {
                        player.message(cx, Some("Nothing interesting happens"))?;
                        return Ok(());
                    }
                    if player.get_skills(cx)?.get_level(cx, skill::cooking(cx)?.id(cx)?)?
                        < nn(&cooking_def)?.get_req_level(cx)?
                    {
                        let mut item_name: String = fastrsc_java::string::to_lower_case(
                            &nn(&item.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?,
                        );
                        item_name = if item_name.starts_with("raw ") {
                            text::substring_from(&item_name, 4)?
                        } else {
                            if item_name.starts_with("uncooked ") {
                                text::substring_from(&item_name, 9)?
                            } else {
                                item_name.clone()
                            }
                        };
                        player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some(&format!(
                                "You need a cooking level of {} to cook {}",
                                nn(&cooking_def)?.get_req_level(cx)?,
                                item_name
                            )),
                        )?;
                        return Ok(());
                    }
                    // Some need a RANGE not a FIRE
                    let mut need_oven: bool = false;
                    let mut time_to_cook: i32 = 3;
                    if self.is_oven_food(cx, Some(item))? {
                        need_oven = true;
                        time_to_cook = 5;
                    }
                    if player.get_carried_items(cx)?.get_equipment(cx)?.has_equipped(cx, ItemId::COOKING_CAPE.id())? {
                        time_to_cook = ((time_to_cook as f64) * 0.7) as i32;
                    }
                    if ((object.get_id(cx)? == SceneryId::FIRE.id())
                        || (object.get_id(cx)? == SceneryId::FIREPLACE.id()))
                        && need_oven
                    {
                        player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("You need a proper oven to cook this"),
                        )?;
                        return Ok(());
                    }
                    if item.get_catalog_id(cx)? == ItemId::RAW_OOMLIE_MEAT_PARCEL.id() {
                        player.message(cx, Some("You prepare to cook the Oomlie meat parcel."))?;
                    } else {
                        player.message(cx, Some(&self.cooking_on_message(cx, player, item, object, need_oven)?))?;
                    }
                    let mut repeat: i32 = 1;
                    if nn(&config(cx)?)?.batch_progression(cx)? {
                        repeat = player.get_carried_items(cx)?.get_inventory(cx)?.count_id(
                            cx,
                            item.get_catalog_id(cx)?,
                            Some(false),
                        )?;
                    }
                    startbatch(cx, repeat)?;
                    self.batch_cooking(cx, player, Some(item), time_to_cook, cooking_def, object).await?;
                }
            }
        }
        Ok(())
    }
    pub async fn batch_cooking(
        &self,
        cx: &Cx,
        player: Player,
        mut item: Option<Item>,
        time_to_cook: i32,
        cooking_def: Option<ItemCookingDef>,
        game_object: GameObject,
    ) -> Result<()> {
        if game_object.is_removed(cx)? {
            return Ok(());
        }
        if player.get_skills(cx)?.get_level(cx, skill::cooking(cx)?.id(cx)?)? < nn(&cooking_def)?.get_req_level(cx)? {
            let mut item_name: String = fastrsc_java::string::to_lower_case(
                &nn(&nn(&item)?.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?,
            );
            item_name = if item_name.starts_with("raw ") {
                text::substring_from(&item_name, 4)?
            } else {
                if item_name.starts_with("uncooked ") {
                    text::substring_from(&item_name, 9)?
                } else {
                    item_name.clone()
                }
            };
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some(&format!(
                    "You need a cooking level of {} to cook {}",
                    nn(&cooking_def)?.get_req_level(cx)?,
                    item_name
                )),
            )?;
            return Ok(());
        }
        let cooked_food: Item = Item::new(cx, nn(&cooking_def)?.get_cooked_id(cx)?)?;
        if nn(&config(cx)?)?.want_fatigue(cx)? {
            if (nn(&config(cx)?)?.stop_skilling_fatigued(cx)? >= 2)
                && (player.get_fatigue(cx)? >= player.max_fatigue(cx)?)
            {
                player.message(cx, Some("You are too tired to cook this food"))?;
                return Ok(());
            }
        }
        item = player.get_carried_items(cx)?.get_inventory(cx)?.get(
            cx,
            player.get_carried_items(cx)?.get_inventory(cx)?.get_last_index_by_id(
                cx,
                nn(&item)?.get_catalog_id(cx)?,
                Some(false),
            )?,
        )?;
        if item.is_none() {
            return Ok(());
        }
        thinkbubble(cx, item)?;
        player.play_sound(cx, "cooking")?;
        delay(cx, time_to_cook).await?;
        if player.get_carried_items(cx)?.remove(cx, item)? > ((-1) as i64) {
            if ((!formulae::burn_food(
                cx,
                player,
                nn(&item)?.get_catalog_id(cx)?,
                player.get_skills(cx)?.get_level(cx, skill::cooking(cx)?.id(cx)?)?,
            )?) || (nn(&item)?.get_catalog_id(cx)? == ItemId::RAW_LAVA_EEL.id()))
                || ((nn(&item)?.get_catalog_id(cx)? == ItemId::UNCOOKED_PITTA_BREAD.id())
                    && (player.get_skills(cx)?.get_level(cx, skill::cooking(cx)?.id(cx)?)? >= 58))
            {
                let _ = player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(cooked_food))?;
                player
                    .message(cx, Some(&self.cooked_message(cx, player, cooked_food, self.is_oven_food(cx, item)?)?))?;
                player.inc_exp(cx, skill::cooking(cx)?.id(cx)?, nn(&cooking_def)?.get_exp(cx)?, true)?;
            } else {
                let _ = player
                    .get_carried_items(cx)?
                    .get_inventory(cx)?
                    .add(cx, Some(Item::new(cx, nn(&cooking_def)?.get_burned_id(cx)?)?))?;
                if cooked_food.get_catalog_id(cx)? == ItemId::COOKEDMEAT.id() {
                    player.player_server_message(cx, MessageType::QUEST, Some("You accidentally burn the meat"))?;
                } else {
                    let mut food: String = fastrsc_java::string::to_lower_case(
                        &nn(&cooked_food.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?,
                    );
                    food = if food.contains("pie") { "pie".to_string() } else { food.clone() };
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some(&format!("You accidentally burn the {}", food)),
                    )?;
                }
            }
            // Repeat
            updatebatch(cx)?;
            if (!ifinterrupted(cx)?) && (!isbatchcomplete(cx)?) {
                delay_none(cx).await?;
                Box::pin(self.batch_cooking(cx, player, item, time_to_cook, cooking_def, game_object)).await?;
            }
        }
        Ok(())
    }
    pub fn cook_method(
        &self,
        cx: &Cx,
        player: Player,
        item_id: i32,
        product: i32,
        has_bubble: bool,
        messages: Arr<String>,
    ) -> Result<()> {
        let mut repeat: i32 = 1;
        if nn(&config(cx)?)?.batch_progression(cx)? {
            repeat = player.get_carried_items(cx)?.get_inventory(cx)?.count_id(cx, item_id, Some(false))?;
        }
        startbatch(cx, repeat)?;
        self.batch_inedible_cooking(cx, player, item_id, product, has_bubble, messages.clone())?;
        Ok(())
    }
    pub fn batch_inedible_cooking(
        &self,
        cx: &Cx,
        player: Player,
        item_id: i32,
        product: i32,
        has_bubble: bool,
        messages: Arr<String>,
    ) -> Result<()> {
        if player.get_carried_items(cx)?.has_catalog_id(cx, item_id, Some(false))? {
            if has_bubble {
                thinkbubble(cx, Some(Item::new(cx, item_id)?))?;
            }
            player.play_sound(cx, "cooking")?;
            mes(cx, &messages.to_vec())?;
            let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, item_id)?))?;
            give(cx, Some(player), product, 1)?;
        } else {
            player.message(cx, Some("You don't have all the ingredients"))?;
            return Ok(());
        }
        // TODO: Add back when `mes` is changed to not use a timer (if it ever is).
        // delay();
        updatebatch(cx)?;
        if (!ifinterrupted(cx)?) && (!isbatchcomplete(cx)?) {
            self.batch_inedible_cooking(cx, player, item_id, product, has_bubble, messages.clone())?;
        }
        Ok(())
    }
    pub fn cooking_on_message(
        &self,
        cx: &Cx,
        player: Player,
        item: Item,
        object: GameObject,
        needs_oven: bool,
    ) -> Result<String> {
        let mut item_name: String =
            fastrsc_java::string::to_lower_case(&nn(&item.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?);
        item_name = if item_name.starts_with("raw ") {
            text::substring_from(&item_name, 4)?
        } else {
            if item_name.contains("pie") {
                "pie".to_string()
            } else {
                if item_name.starts_with("uncooked ") {
                    text::substring_from(&item_name, 9)?
                } else {
                    item_name.clone()
                }
            }
        };
        let is_gen_meat: bool = formulae::is_general_meat(cx, item)?;
        if is_gen_meat {
            item_name = "meat".to_string();
        }
        let mut message: String = format!(
            "You cook the {} on the {}{}",
            item_name,
            (if ((object.get_id(cx)? == SceneryId::FIRE.id()) || (object.get_id(cx)? == SceneryId::FIREPLACE.id())) {
                "fire".to_string()
            } else {
                "stove".to_string()
            }),
            (if is_gen_meat { "...".to_string() } else { "".to_string() })
        );
        if needs_oven {
            message = format!("You cook the {} in the oven...", item_name);
        }
        return Ok(message.clone());
    }
    pub fn cooked_message(&self, cx: &Cx, player: Player, cooked_food: Item, needs_oven: bool) -> Result<String> {
        let mut message: String = format!(
            "The {} is now nicely cooked",
            fastrsc_java::string::to_lower_case(&nn(&cooked_food.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?)
        );
        if cooked_food.get_catalog_id(cx)? == ItemId::COOKEDMEAT.id() {
            message = "The meat is now nicely cooked".to_string();
        }
        if needs_oven {
            let mut cooked_pastry_food: String = fastrsc_java::string::to_lower_case(
                &nn(&cooked_food.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?,
            );
            cooked_pastry_food =
                if cooked_pastry_food.contains("pie") { "pie".to_string() } else { cooked_pastry_food.clone() };
            message = format!("You remove the {} from the oven", cooked_pastry_food);
        }
        return Ok(message.clone());
    }
    pub fn is_oven_food(&self, cx: &Cx, item: Option<Item>) -> Result<bool> {
        return Ok(data_conversions::in_array(
            cx,
            Some(arr![
                ItemId::BREAD_DOUGH.id(),
                ItemId::UNCOOKED_APPLE_PIE.id(),
                ItemId::UNCOOKED_MEAT_PIE.id(),
                ItemId::UNCOOKED_REDBERRY_PIE.id(),
                ItemId::UNCOOKED_PUMPKIN_PIE.id(),
                ItemId::UNCOOKED_WHITE_PUMPKIN_PIE.id(),
                ItemId::UNCOOKED_PIZZA.id(),
                ItemId::UNCOOKED_CAKE.id(),
                ItemId::UNCOOKED_PITTA_BREAD.id(),
            ]),
            nn(&item)?.get_catalog_id(cx)?,
        )?); // Bread
        // Apple Pie
        // Meat Pie
        // Redberry Pie
        // Pumpkin Pie (custom)
        // White Pumpkin Pie (custom)
        // Pizza
        // Cake
        // Pitta Bread
    }
}
impl UseLocTrigger for ObjectCooking {
    fn on_use_loc<'a>(&'a self, cx: &'a Cx, owner: Player, object: GameObject, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (object.get_id(cx)? == SceneryId::COOKS_RANGE.id())
                && (owner.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::COOKS_ASSISTANT)? > (-1))
            {
                let cook: Option<Npc> = ifnearvisnpc(cx, Some(owner), NpcId::COOK.id(), 20)?;
                if cook.is_some() {
                    npcsay(cx, Some(owner), cook, &["Hey! Who said you could use that?"]).await?;
                }
            } else {
                self.handle_cooking(cx, item, owner, object).await?;
            }
            Ok(())
        })
    }
    fn block_use_loc(&self, cx: &Cx, player: Player, obj: GameObject, item: Item) -> Result<bool> {
        let ids: Arr<i32> = arr![
            SceneryId::FIRE.id(),
            SceneryId::RANGE.id(),
            SceneryId::COOKS_RANGE.id(),
            SceneryId::FIREPLACE.id(),
            SceneryId::RANGE_CARNILLEAN.id(),
            SceneryId::RANGE_TUTORIAL_ISLAND.id(),
        ];
        arrays::sort(cx, ids.clone())?;
        if ((((item.get_catalog_id(cx)? == ItemId::RAW_OOMLIE_MEAT.id())
            || (item.get_catalog_id(cx)? == ItemId::SEAWEED.id()))
            || (item.get_catalog_id(cx)? == ItemId::UNCOOKED_SWAMP_PASTE.id()))
            || (item.get_catalog_id(cx)? == ItemId::COOKEDMEAT.id()))
            && (arrays::binary_search(cx, ids.clone(), obj.get_id(cx)?)? >= 0)
        {
            return Ok(true);
        }
        if (((item.get_catalog_id(cx)? == ItemId::POISON.id())
            && (obj.get_id(cx)? == SceneryId::RANGE_CARNILLEAN.id()))
            && (obj.get_x(cx)? == 618))
            && (obj.get_y(cx)? == 3453)
        {
            return Ok(true);
        }
        // Gnome Cooking Items
        if ((((((item.get_catalog_id(cx)? == ItemId::GNOMEBATTA_DOUGH.id())
            || (item.get_catalog_id(cx)? == ItemId::GNOMEBOWL_DOUGH.id()))
            || (item.get_catalog_id(cx)? == ItemId::GNOMECRUNCHIE_DOUGH.id()))
            || (item.get_catalog_id(cx)? == ItemId::GNOMEBATTA.id()))
            || (item.get_catalog_id(cx)? == ItemId::GNOMEBOWL.id()))
            || (item.get_catalog_id(cx)? == ItemId::GNOMECRUNCHIE.id()))
            || (item.get_catalog_id(cx)? == ItemId::FULL_COCKTAIL_GLASS.id())
        {
            return Ok(false);
        }
        if (item.get_catalog_id(cx)? == ItemId::NECRONOMICON.id())
            && ((obj.get_id(cx)? == SceneryId::FIRE.id()) || (obj.get_id(cx)? == SceneryId::FIREPLACE.id()))
        {
            return Ok(true);
        }
        let cooking_def: Option<ItemCookingDef> = item.get_cooking_def(cx, player.get_world(cx)?)?;
        return Ok(cooking_def.is_some() && (arrays::binary_search(cx, ids.clone(), obj.get_id(cx)?)? >= 0));
    }
}
