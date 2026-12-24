// Translated from fastrsc/content/plugins/authentic/skills/fishing/Fishing.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::content::enchanted_crowns;
use fastrsc_content_api::api::external::entity_handler::EntityHandler;
use fastrsc_content_api::api::external::game_object_def::GameObjectDef;
use fastrsc_content_api::api::external::object_fish_def::ObjectFishDef;
use fastrsc_content_api::api::external::object_fishing_def::ObjectFishingDef;
use fastrsc_content_api::api::model::container::inventory::Inventory;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::ground_item::GroundItem;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::ifinterrupted;
use fastrsc_content_api::api::plugins::functions::in_array;
use fastrsc_content_api::api::plugins::functions::in_array_object_objects;
use fastrsc_content_api::api::plugins::functions::in_array_objects_objects;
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
use fastrsc_content_api::ext::org::apache::logging::log4j::log_manager;
use fastrsc_content_api::ext::org::apache::logging::log4j::logger::Logger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

/// The static fields of `Fishing` that are no constants, one set per world.
pub struct FishingStatics {
    pub logger: Field<Logger>,
}
impl Statics for FishingStatics {
    fn init(cx: &Cx) -> Result<Self> {
        #[allow(unused_mut)]
        let mut st_logger: Logger = log_manager::get_logger(cx, &"Fishing".to_string())?;
        Ok(FishingStatics { logger: Field::new(st_logger) })
    }
}
pub struct Fishing {
    me: Weak<Fishing>,
}
impl Fishing {
    pub const TUTORIAL_FISH_ID: i32 = 493;
    pub const DEPLETED_FISH_ROCK_ID: i32 = 668;
    pub fn new(cx: &Cx) -> Result<Rc<Fishing>> {
        Ok(Rc::new_cyclic(|me| Fishing { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Fishing> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn get_fish(
        &self,
        cx: &Cx,
        object_fishing_def: Option<ObjectFishingDef>,
        fishing_level: i32,
    ) -> Result<Option<ObjectFishDef>> {
        return Ok(nn(&object_fishing_def)?.fishing_attempt_result(cx, fishing_level)?);
    }
    pub async fn handle_fishing(
        &self,
        cx: &Cx,
        object: GameObject,
        player: Player,
        click: i32,
        command: String,
    ) -> Result<()> {
        let entity_handler: EntityHandler = player.get_world(cx)?.get_server(cx)?.get_entity_handler(cx)?;
        let def: Option<ObjectFishingDef> = entity_handler.get_object_fishing_def(cx, object.get_id(cx)?, click)?;
        let inventory: Inventory = player.get_carried_items(cx)?.get_inventory(cx)?;
        if (def.is_none() || (!player.within_range(cx, object, 1)?)) || self.is_fatigued(cx, player)? {
            return Ok(());
        }
        if (object.get_id(cx)? == Fishing::TUTORIAL_FISH_ID)
            && (player.get_skills(cx)?.get_experience(cx, skill::fishing(cx)?.id(cx)?)? >= 200)
        {
            mes(cx, &["that's enough fishing for now"])?;
            delay(cx, 3).await?;
            mes(cx, &["go through the next door to continue the tutorial"])?;
            delay(cx, 3).await?;
            return Ok(());
        }
        if !self.is_fishing_level_ok(cx, entity_handler, object, player, command.clone(), def)? {
            return Ok(());
        }
        if !self.has_net(cx, def, entity_handler, player, inventory, command.clone())? {
            return Ok(());
        }
        if !self.has_bait(cx, def, player, inventory)? {
            return Ok(());
        }
        let mut repeat: i32 = 1;
        if nn(&config(cx)?)?.batch_progression(cx)? {
            repeat = formulae::get_repeat_times(cx, player, skill::fishing(cx)?.id(cx)?)?;
        }
        startbatch(cx, repeat)?;
        self.batch_fishing(cx, entity_handler, player, def, object).await?;
        Ok(())
    }
    pub fn has_bait(
        &self,
        cx: &Cx,
        def: Option<ObjectFishingDef>,
        player: Player,
        inventory: Inventory,
    ) -> Result<bool> {
        let bait_id: i32 = nn(&def)?.get_bait_id(cx)?;
        if bait_id >= 0 {
            if inventory.count_id(cx, bait_id, Some(false))? <= 0 {
                player.player_server_message(cx, MessageType::QUEST, Some(&self.out_of_bait(cx, bait_id)?))?;
                return Ok(false);
            }
        }
        return Ok(true);
    }
    pub fn has_net(
        &self,
        cx: &Cx,
        def: Option<ObjectFishingDef>,
        entity_handler: EntityHandler,
        player: Player,
        inventory: Inventory,
        command: String,
    ) -> Result<bool> {
        let net_id: i32 = nn(&def)?.get_net_id(cx)?;
        if inventory.count_id(cx, net_id, Some(false))? <= 0 {
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some(&format!(
                    "You need a {} to {} {}",
                    fastrsc_java::string::to_lower_case(&nn(&entity_handler.get_item_def(cx, net_id)?)?.get_name(cx)?),
                    (if (command == "lure") || (command == "bait") {
                        command.clone()
                    } else {
                        if nn(&def)?.get_bait_id(cx)? > 0 { "bait".to_string() } else { "catch".to_string() }
                    }),
                    (if !command.contains("cage") {
                        "these fish".to_string()
                    } else {
                        format!(
                            "{}s",
                            text::substring_from(
                                &fastrsc_java::string::to_lower_case(
                                    &nn(&entity_handler
                                        .get_item_def(cx, nn(&nn(&def)?.get_fish_defs(cx)?.get(0)?)?.get_id(cx)?)?)?
                                    .get_name(cx)?
                                ),
                                4
                            )?
                        )
                    })
                )),
            )?;
            return Ok(false);
        }
        return Ok(true);
    }
    pub fn is_fishing_level_ok(
        &self,
        cx: &Cx,
        entity_handler: EntityHandler,
        object: GameObject,
        player: Player,
        command: String,
        def: Option<ObjectFishingDef>,
    ) -> Result<bool> {
        if player.get_skills(cx)?.get_level(cx, skill::fishing(cx)?.id(cx)?)?
            < nn(&def)?.get_req_level(cx, player.get_world(cx)?)?
        {
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some(&format!(
                    "You need at least level {} {} {}",
                    nn(&def)?.get_req_level(cx, player.get_world(cx)?)?,
                    self.fishing_requirement_string(cx, object, command.clone())?,
                    (if !command.contains("cage") {
                        "these fish".to_string()
                    } else {
                        format!(
                            "{}s",
                            text::substring_from(
                                &fastrsc_java::string::to_lower_case(
                                    &nn(&entity_handler
                                        .get_item_def(cx, nn(&nn(&def)?.get_fish_defs(cx)?.get(0)?)?.get_id(cx)?)?)?
                                    .get_name(cx)?
                                ),
                                4
                            )?
                        )
                    })
                )),
            )?;
            return Ok(false);
        }
        return Ok(true);
    }
    pub fn test_big_net_fishing(&self, cx: &Cx, level: i32, trials: i32, player: Player) -> Result<()> {
        let big_net: Option<ObjectFishingDef> =
            player.get_world(cx)?.get_server(cx)?.get_entity_handler(cx)?.get_object_fishing_def(cx, 261, 0)?;
        if big_net.is_none() {
            cx.statics::<FishingStatics>()?
                .logger
                .get()
                .error_str(cx, "Somehow bigNet fishing spot isn't defined. Check your cache files.")?;
            return Ok(());
        }
        let fish_lst: List<ObjectFishDef> = List::new();
        for i in 0..trials {
            self.do_big_net_fishing_roll(cx, fish_lst.clone(), big_net, level)?;
        }
        // tally results
        let results: Arr<i32> = Arr::filled(1290, 0)?;
        for fish in fish_lst.to_vec() {
            results.set(fish.get_id(cx)?, results.get(fish.get_id(cx)?)? + 1)?;
        }
        mes(cx, &[format!("@whi@At level @gre@{}@whi@ in @gre@{}@whi@ attempts:", level, trials).as_str()])?;
        for i in 0..1290 {
            if results.get(i)? > 0 {
                mes(cx, &[format!("@whi@We got @gre@{}@whi@ of id @mag@{}", results.get(i)?, i).as_str()])?;
            }
        }
        Ok(())
    }
    pub async fn batch_fishing(
        &self,
        cx: &Cx,
        entity_handler: EntityHandler,
        player: Player,
        def: Option<ObjectFishingDef>,
        object: GameObject,
    ) -> Result<()> {
        let inventory: Inventory = player.get_carried_items(cx)?.get_inventory(cx)?;
        let net_id: i32 = nn(&def)?.get_net_id(cx)?;
        let bait_id: i32 = nn(&def)?.get_bait_id(cx)?;
        player.player_server_message(
            cx,
            MessageType::QUEST,
            Some(&format!("You attempt to catch {}", self.try_to_catch_fish_string(cx, def)?)),
        )?;
        player.play_sound(cx, "fish")?;
        thinkbubble(cx, Some(Item::new(cx, nn(&def)?.get_net_id(cx)?)?))?;
        delay(cx, 4).await?;
        if !self.has_bait(cx, def, player, inventory)? {
            return Ok(());
        }
        if self.is_fatigued(cx, player)? {
            return Ok(());
        }
        let fish_lst: List<ObjectFishDef> = List::new();
        let obj: Option<GameObject> = nn(&player.get_view_area(cx)?)?.get_game_object(
            cx,
            object.get_id(cx)?,
            object.get_x(cx)?,
            object.get_y(cx)?,
        )?;
        let mut a_fish_def: Option<ObjectFishDef> = None;
        if object.get_id(cx)? == Fishing::TUTORIAL_FISH_ID {
            // Tutorial Island Shrimp
            a_fish_def = self.get_fish(cx, def, player.get_skills(cx)?.get_level(cx, skill::fishing(cx)?.id(cx)?)?)?;
            if a_fish_def.is_some() {
                fish_lst.add(nn(&a_fish_def)?);
            }
            if fish_lst.size() > 0 {
                player.player_server_message(cx, MessageType::QUEST, Some("You catch some shrimps"))?;
                let _ = inventory.add(cx, Some(Item::new(cx, fish_lst.get(0)?.get_id(cx)?)?))?;
                player.inc_exp(cx, skill::fishing(cx)?.id(cx)?, fish_lst.get(0)?.get_exp(cx)?, true)?;
                if player.get_cache(cx)?.has_key(cx, Some("tutorial"))?
                    && (player.get_cache(cx)?.get_int(cx, "tutorial")? == 41)
                {
                    player.get_cache(cx)?.set(cx, "tutorial", 42)?;
                }
            } else {
                // it is authentic that this message only appears until you have caught your first shrimp.
                if player.get_cache(cx)?.has_key(cx, Some("tutorial"))?
                    && (player.get_cache(cx)?.get_int(cx, "tutorial")? == 41)
                {
                    player.message(cx, Some("keep trying, you'll catch something soon"))?;
                } else {
                    player.player_server_message(cx, MessageType::QUEST, Some("You fail to catch anything"))?;
                }
            }
        } else if net_id == ItemId::BIG_NET.id() {
            let big_net: Option<ObjectFishingDef> = entity_handler.get_object_fishing_def(cx, 261, 0)?;
            if big_net.is_none() {
                cx.statics::<FishingStatics>()?
                    .logger
                    .get()
                    .error_str(cx, "Somehow bigNet fishing spot isn't defined. Check your cache files.")?;
                return Ok(());
            }
            // add the fish gained to fishLst, report how many rolls were able to be done
            let fish_rolls: i32 = self.do_big_net_fishing_roll(
                cx,
                fish_lst.clone(),
                big_net,
                player.get_skills(cx)?.get_level(cx, skill::fishing(cx)?.id(cx)?)?,
            )?;
            //check if the spot is still active
            if player.get_config(cx)?.shared_gathering_resources(cx)? && obj.is_none() {
                player.player_server_message(cx, MessageType::QUEST, Some("You fail to catch anything"))?;
                return Ok(());
            }
            // award the fish
            for fish_def in fish_lst.to_vec() {
                let fish: Item = Item::new(cx, fish_def.get_id(cx)?)?;
                match ItemId::get_by_id(cx, fish_def.get_id(cx)?)? {
                    // NOTICE: Don't obfuscate this by making it a one liner.
                    // Needed to be on separate lines for Language Translations.
                    ItemId::RAW_BASS => {
                        player.player_server_message(cx, MessageType::QUEST, Some("You catch a bass"))?;
                    }
                    ItemId::RAW_COD => {
                        player.player_server_message(cx, MessageType::QUEST, Some("You catch a cod"))?;
                    }
                    ItemId::RAW_MACKEREL => {
                        player.player_server_message(cx, MessageType::QUEST, Some("You catch a mackerel"))?;
                    }
                    ItemId::OYSTER => {
                        player.player_server_message(cx, MessageType::QUEST, Some("You catch an oyster shell"))?;
                    }
                    ItemId::CASKET => {
                        player.player_server_message(cx, MessageType::QUEST, Some("You catch a casket"))?;
                    }
                    ItemId::BOOTS => {
                        player.player_server_message(cx, MessageType::QUEST, Some("You catch some boots"))?;
                    }
                    ItemId::LEATHER_GLOVES => {
                        player.player_server_message(cx, MessageType::QUEST, Some("You catch some gloves"))?;
                    }
                    ItemId::SEAWEED => {
                        player.player_server_message(cx, MessageType::QUEST, Some("You catch some seaweed"))?;
                    }
                    _ => {
                        player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("You catch something really surprising: a bug! Please report this bug!"),
                        )?;
                    }
                }
                let _ = player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(fish))?;
                player.inc_exp(cx, skill::fishing(cx)?.id(cx)?, fish_def.get_exp(cx)?, true)?;
            }
            if (fish_lst.size() == 0) && (fish_rolls == 9) {
                // An erroneous (mostly authentic) additional check on fishRolls here,
                // so that this message doesn't appear unless all rolls were possible at the player's fishing level.
                //
                // It was likely a NPE or array index out of bounds in the original source, like checking the result
                // of the fish in some array while awarding the fish, or just referencing some null value...
                // Because there's only 7 / 9  of the fish expected, the fishing script crashes & doesn't make it to this message.
                //
                // It would be rather ugly to emulate that at this time, so instead I'm checking fishRolls
                // Which is functionally the same except our script doesn't crash.
                player.player_server_message(cx, MessageType::QUEST, Some("You fail to catch anything"))?;
            }
            // Check if fishing spot should inauthentically deplete
            if fish_lst.size() > 0 {
                self.handle_depletable_fishing(cx, player, def, object)?;
            }
        } else {
            // NOT big net fishing & NOT tutorial island shrimp; normal fishing
            // Roll for fish to be given to user
            a_fish_def = self.get_fish(cx, def, player.get_skills(cx)?.get_level(cx, skill::fishing(cx)?.id(cx)?)?)?;
            if a_fish_def.is_some() {
                fish_lst.add(nn(&a_fish_def)?);
            }
            if fish_lst.size() == 0 {
                player.player_server_message(cx, MessageType::QUEST, Some("You fail to catch anything"))?;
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
            } else {
                //check if the spot is still active
                if player.get_config(cx)?.shared_gathering_resources(cx)? && obj.is_none() {
                    player.player_server_message(cx, MessageType::QUEST, Some("You fail to catch anything"))?;
                    return Ok(());
                }
                // Award the fish
                let fish: Item = Item::new(cx, fish_lst.get(0)?.get_id(cx)?)?;
                // check & remove bait
                if bait_id >= 0 {
                    let idx: i32 = player.get_carried_items(cx)?.get_inventory(cx)?.get_last_index_by_id(
                        cx,
                        bait_id,
                        Some(false),
                    )?;
                    let bait: Option<Item> = player.get_carried_items(cx)?.get_inventory(cx)?.get(cx, idx)?;
                    if bait.is_none() {
                        // should not be reachable unless threading bug; this was already checked
                        if player.get_carried_items(cx)?.get_inventory(cx)?.count_id(cx, bait_id, Some(false))? <= 0 {
                            player.player_server_message(
                                cx,
                                MessageType::QUEST,
                                Some(&self.out_of_bait(cx, bait_id)?),
                            )?;
                            return Ok(());
                        }
                    }
                    let _ = player.get_carried_items(cx)?.remove(
                        cx,
                        Some(Item::new_i32_i32_bool_i64(
                            cx,
                            nn(&bait)?.get_catalog_id(cx)?,
                            1,
                            false,
                            nn(&bait)?.get_item_id(cx)?,
                        )?),
                    )?;
                }
                match ItemId::get_by_id(cx, fish.get_catalog_id(cx)?)? {
                    // NOTICE: Don't obfuscate this by making it a one liner.
                    // Needed to be on separate lines for Language Translations.
                    ItemId::RAW_SHARK => {
                        player.player_server_message(cx, MessageType::QUEST, Some("You catch a shark!"))?;
                    }
                    ItemId::RAW_SHRIMP => {
                        player.player_server_message(cx, MessageType::QUEST, Some("You catch some shrimps"))?;
                    }
                    ItemId::RAW_ANCHOVIES => {
                        player.player_server_message(cx, MessageType::QUEST, Some("You catch some anchovies"))?;
                    }
                    _ => {
                        // TODO: may need to separate all these out for Language Translations
                        let fish_name: String = fastrsc_java::string::to_lower_case(
                            &nn(&fish.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?,
                        )
                        .replace("raw ", "");
                        player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some(&format!("You catch a {}", fish_name)),
                        )?;
                    }
                }
                let _ = inventory.add(cx, Some(fish))?;
                player.inc_exp(cx, skill::fishing(cx)?.id(cx)?, fish_lst.get(0)?.get_exp(cx)?, true)?;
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
                            fish.get_catalog_id(cx)?,
                            player.get_x(cx)?,
                            player.get_y(cx)?,
                            1,
                            Some(player),
                        )?,
                        player.get_config(cx)?.game_tick(cx)? * 50,
                    )?;
                    enchanted_crowns::use_charge(cx, player, ItemId::CROWN_OF_THE_ITEMS)?;
                }
                // Inauthentically check if the fishing spot should deplete
                self.handle_depletable_fishing(cx, player, def, object)?;
            }
        }
        // If object has depleted, kill batch
        let fishing_spot: Option<GameObject> = nn(&player.get_view_area(cx)?)?.get_game_object(
            cx,
            object.get_id(cx)?,
            object.get_x(cx)?,
            object.get_y(cx)?,
        )?;
        if fishing_spot.is_none() {
            stopbatch(cx)?;
            return Ok(());
        }
        // Repeat
        updatebatch(cx)?;
        if (!ifinterrupted(cx)?) && (!isbatchcomplete(cx)?) {
            delay_none(cx).await?;
            Box::pin(self.batch_fishing(cx, entity_handler, player, def, object)).await?;
        }
        Ok(())
    }
    pub fn handle_depletable_fishing(
        &self,
        cx: &Cx,
        player: Player,
        def: Option<ObjectFishingDef>,
        object: GameObject,
    ) -> Result<()> {
        if nn(&config(cx)?)?.fishing_spots_depletable(cx)?
            && (data_conversions::random(cx, 1, 250)? <= nn(&def)?.get_depletion(cx)?)
        {
            let obj: Option<GameObject> = nn(&player.get_view_area(cx)?)?.get_game_object(
                cx,
                object.get_id(cx)?,
                object.get_x(cx)?,
                object.get_y(cx)?,
            )?;
            if (obj.is_some() && (nn(&obj)?.get_id(cx)? == object.get_id(cx)?)) && (nn(&def)?.get_respawn_time(cx)? > 0)
            {
                let new_object: GameObject = GameObject::new(
                    cx,
                    player.get_world(cx)?,
                    object.get_location(cx)?,
                    Fishing::DEPLETED_FISH_ROCK_ID,
                    object.get_direction(cx)?,
                    object.get_type(cx)?,
                )?;
                player.get_world(cx)?.replace_game_object(cx, Some(object), Some(new_object))?;
                player.get_world(cx)?.delayed_spawn_object_game_object_loc_i32_bool(
                    cx,
                    nn(&obj)?.get_loc(cx)?,
                    nn(&def)?.get_respawn_time(cx)? * nn(&config(cx)?)?.game_tick(cx)?,
                    true,
                )?;
            }
        }
        Ok(())
    }
    pub fn do_big_net_fishing_roll(
        &self,
        cx: &Cx,
        fish_lst: List<ObjectFishDef>,
        big_net: Option<ObjectFishingDef>,
        player_level: i32,
    ) -> Result<i32> {
        // Roll for fish. Each of the 8 fish get 1 roll each except mackerel, those get 2 rolls.
        // Based on jmod tweet & consistent with the data we have on this. The double mackerel roll can be seen in replays.
        let mut fish_rolls: i32 = 0;
        for fish in nn(&big_net)?.get_fish_defs(cx)?.to_vec().into_iter().flatten() {
            if player_level >= fish.get_req_level(cx)? {
                let rolls: i32 = if fish.get_id(cx)? == ItemId::RAW_MACKEREL.id() { 2 } else { 1 }; // mackerel get 2 rolls, all others get 1 roll
                for roll in 0..rolls {
                    fish_rolls += 1;
                    if nn(&fish.rate(cx)?)?.get(player_level)? > data_conversions::random_double(cx)? {
                        fish_lst.add(fish);
                    }
                }
            }
        }
        return Ok(fish_rolls); // mmmm, delicious fish rolls...
    }
    pub fn out_of_bait(&self, cx: &Cx, bait_id: i32) -> Result<String> {
        if bait_id == ItemId::FISHING_BAIT.id() {
            return Ok("You don't have any fishing bait left".to_string());
            // /1e_Luis/Quests/Heroes Quest/Heroes Quest Pt1
        }
        if bait_id == ItemId::FEATHER.id() {
            return Ok("You don't have any feathers left to lure the fish".to_string());
            // /flying sno/flying sno (redacted chat) replays/fsnom2@aol.com/07-30-2018 09.06.45
        }
        return Ok("You are out of an unknown bait. Please report this.".to_string());
    }
    pub fn fishing_requirement_string(&self, cx: &Cx, obj: GameObject, command: String) -> Result<String> {
        let mut name: String = "".to_string();
        if command == "bait" {
            name = "fishing to bait".to_string();
        } else if command == "lure" {
            name = "fishing to lure".to_string();
        } else if command == "net" {
            name = "fishing to net".to_string();
        } else if command == "harpoon" {
            name = "fishing to harpoon".to_string();
        } else if command == "cage" {
            name = "fishing to catch".to_string();
        }
        return Ok(name.clone());
    }
    pub fn try_to_catch_fish_string(&self, cx: &Cx, def: Option<ObjectFishingDef>) -> Result<String> {
        let mut name: String = "".to_string();
        if nn(&def)?.get_net_id(cx)? == ItemId::NET.id() {
            name = "some fish".to_string();
        } else if nn(&def)?.get_net_id(cx)? == ItemId::LOBSTER_POT.id() {
            name = "a lobster".to_string();
        } else {
            name = "a fish".to_string();
        }
        return Ok(name.clone());
    }
    pub fn is_fatigued(&self, cx: &Cx, player: Player) -> Result<bool> {
        if nn(&config(cx)?)?.want_fatigue(cx)? {
            if (nn(&config(cx)?)?.stop_skilling_fatigued(cx)? >= 1)
                && (player.get_fatigue(cx)? >= player.max_fatigue(cx)?)
            {
                player.player_server_message(cx, MessageType::QUEST, Some("You are too tired to catch this fish"))?;
                return Ok(true);
            }
        }
        return Ok(false);
    }
}
impl OpLocTrigger for Fishing {
    fn on_op_loc<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        object: GameObject,
        command: String,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if ((((command == "lure") || (command == "bait")) || (command == "net")) || (command == "harpoon"))
                || (command == "cage")
            {
                if player.get_config(cx)?.gather_tool_on_scenery(cx)? {
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some(&format!("You need to use the appropriate tool on the spot to {} the fish", command)),
                    )?;
                    return Ok(());
                }
                self.handle_fishing(cx, object, player, player.click(cx)?, command.clone()).await?;
            }
            Ok(())
        })
    }
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        //special hemenster fishing spots
        if (((obj.get_id(cx)? == 351) || (obj.get_id(cx)? == 352)) || (obj.get_id(cx)? == 353))
            || (obj.get_id(cx)? == 354)
        {
            return Ok(false);
        }
        if ((((command == "lure") || (command == "bait")) || (command == "net")) || (command == "harpoon"))
            || (command == "cage")
        {
            return Ok(true);
        }
        return Ok(false);
    }
}
impl UseLocTrigger for Fishing {
    fn on_use_loc<'a>(&'a self, cx: &'a Cx, player: Player, object: GameObject, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let def: Option<GameObjectDef> = player
                .get_world(cx)?
                .get_server(cx)?
                .get_entity_handler(cx)?
                .get_game_object_def(cx, object.get_id(cx)?)?;
            if ((in_array(cx, item.get_catalog_id(cx)?, Some(formulae::fishing_tool_ids(cx)?))?
                && (player.get_config(cx)?.gather_tool_on_scenery(cx)?
                    || (!player.get_client_limitations(cx)?.supports_click_fish(cx)?)))
                && def.is_some())
                && in_array_objects_objects(
                    cx,
                    arr![
                        Obj::from(fastrsc_java::string::to_lower_case(&nn(&nn(&def)?.command1(cx)?)?)),
                        Obj::from(fastrsc_java::string::to_lower_case(&nn(&nn(&def)?.command2(cx)?)?)),
                    ],
                    &[
                        Obj::from("lure".to_string()),
                        Obj::from("bait".to_string()),
                        Obj::from("net".to_string()),
                        Obj::from("harpoon".to_string()),
                        Obj::from("cage".to_string()),
                    ],
                )?
            {
                let mut command: String = "".to_string();
                if (item.get_catalog_id(cx)? == ItemId::NET.id()) || (item.get_catalog_id(cx)? == ItemId::BIG_NET.id())
                {
                    command = "net".to_string();
                } else if (item.get_catalog_id(cx)? == ItemId::FISHING_ROD.id())
                    || (item.get_catalog_id(cx)? == ItemId::OILY_FISHING_ROD.id())
                {
                    command = "bait".to_string();
                } else if item.get_catalog_id(cx)? == ItemId::FLY_FISHING_ROD.id() {
                    command = "lure".to_string();
                } else if item.get_catalog_id(cx)? == ItemId::LOBSTER_POT.id() {
                    command = "cage".to_string();
                } else if item.get_catalog_id(cx)? == ItemId::HARPOON.id() {
                    command = "harpoon".to_string();
                }
                if in_array_object_objects(
                    cx,
                    Obj::from(command.clone()),
                    &[
                        Obj::from(fastrsc_java::string::to_lower_case(&nn(&nn(&def)?.command1(cx)?)?)),
                        Obj::from(fastrsc_java::string::to_lower_case(&nn(&nn(&def)?.command2(cx)?)?)),
                    ],
                )? {
                    player.set_click(
                        cx,
                        if nn(&def)?
                            .command1(cx)?
                            .as_deref()
                            .is_some_and(|x| fastrsc_java::string::equals_ignore_case(&command, x))
                        {
                            0
                        } else {
                            1
                        },
                    )?;
                    self.handle_fishing(cx, object, player, player.click(cx)?, command.clone()).await?;
                } else {
                    player.message(cx, Some("Nothing interesting happens"))?;
                }
            }
            Ok(())
        })
    }
    fn block_use_loc(&self, cx: &Cx, player: Player, obj: GameObject, item: Item) -> Result<bool> {
        //special hemenster fishing spots
        if (((obj.get_id(cx)? == 351) || (obj.get_id(cx)? == 352)) || (obj.get_id(cx)? == 353))
            || (obj.get_id(cx)? == 354)
        {
            return Ok(false);
        }
        let def: Option<GameObjectDef> =
            player.get_world(cx)?.get_server(cx)?.get_entity_handler(cx)?.get_game_object_def(cx, obj.get_id(cx)?)?;
        if ((in_array(cx, item.get_catalog_id(cx)?, Some(formulae::fishing_tool_ids(cx)?))?
            && (player.get_config(cx)?.gather_tool_on_scenery(cx)?
                || (!player.get_client_limitations(cx)?.supports_click_fish(cx)?)))
            && def.is_some())
            && in_array_objects_objects(
                cx,
                arr![
                    Obj::from(fastrsc_java::string::to_lower_case(&nn(&nn(&def)?.command1(cx)?)?)),
                    Obj::from(fastrsc_java::string::to_lower_case(&nn(&nn(&def)?.command2(cx)?)?)),
                ],
                &[
                    Obj::from("lure".to_string()),
                    Obj::from("bait".to_string()),
                    Obj::from("net".to_string()),
                    Obj::from("harpoon".to_string()),
                    Obj::from("cage".to_string()),
                ],
            )?
        {
            return Ok(true);
        }
        return Ok(false);
    }
}
