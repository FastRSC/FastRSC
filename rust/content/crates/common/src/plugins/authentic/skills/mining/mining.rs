// Translated from fastrsc/content/plugins/authentic/skills/mining/Mining.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::scenery_id::SceneryId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::content::enchanted_crowns;
use fastrsc_content_api::api::content::skill_capes;
use fastrsc_content_api::api::external::game_object_def::GameObjectDef;
use fastrsc_content_api::api::external::object_mining_def::ObjectMiningDef;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::ground_item::GroundItem;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::changeloc;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::get_current_level;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifinterrupted;
use fastrsc_content_api::api::plugins::functions::in_array;
use fastrsc_content_api::api::plugins::functions::isbatchcomplete;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::functions::startbatch;
use fastrsc_content_api::api::plugins::functions::stopbatch;
use fastrsc_content_api::api::plugins::functions::thinkbubble;
use fastrsc_content_api::api::plugins::functions::updatebatch;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::plugins::triggers::use_loc_trigger::UseLocTrigger;
use fastrsc_content_api::api::server_configuration::ServerConfiguration;
use fastrsc_content_api::api::util::rng::rng;
use fastrsc_content_api::api::util::rng::scope::Scope;
use fastrsc_content_api::api::util::rng::streams;
use fastrsc_content_api::api::util::rsc::data_conversions;
use fastrsc_content_api::api::util::rsc::formulae;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
use fastrsc_content_api::ext::java::util::random::Random;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

/// The static fields of `Mining` that are no constants, one set per world.
pub struct MiningStatics {
    /// Jagex's ticks a rock stays empty, by rock id, for each rock whose ObjectMining.xml time is upstream's own, that time
    /// first, in seconds: copper and tin 10, iron 20, coal 100, gold, Family Crest's gold and silver 200, mithril 400,
    /// adamantite and blurite 800, runite 2,400, clay 5. The tutorial's tin and Tourist Trap's jail rocks are not here.
    pub jagex_empty_ticks: Field<Map<i32, Arr<i32>>>,
}
impl Statics for MiningStatics {
    fn init(cx: &Cx) -> Result<Self> {
        #[allow(unused_mut)]
        let mut st_jagex_empty_ticks: Map<i32, Arr<i32>> = Map::of_entries(vec![
            (100, arr![4, 10,]),
            (101, arr![4, 10,]),
            (104, arr![4, 10,]),
            (105, arr![4, 10,]),
            (102, arr![7, 20,]),
            (103, arr![7, 20,]),
            (110, arr![25, 100,]),
            (111, arr![25, 100,]),
            (112, arr![70, 200,]),
            (113, arr![70, 200,]),
            (315, arr![70, 200,]),
            (195, arr![70, 200,]),
            (196, arr![70, 200,]),
            (106, arr![110, 400,]),
            (107, arr![110, 400,]),
            (108, arr![220, 800,]),
            (109, arr![220, 800,]),
            (176, arr![510, 800,]),
            (210, arr![900, 2400,]),
            (211, arr![900, 2400,]),
            (114, arr![2, 5,]),
            (115, arr![2, 5,]),
        ]);
        Ok(MiningStatics { jagex_empty_ticks: Field::new(st_jagex_empty_ticks) })
    }
}
pub struct Mining {
    me: Weak<Mining>,
}
impl Mining {
    /// The gem table's nothing: the swing slips, with no ore and no gem.
    pub const SLIP: i32 = -2;
    /// Family Crest's gold rock, which gives perfect gold (ObjectMining.xml).
    pub const FAMILY_CREST_GOLD_ROCK: i32 = 315;
    pub fn new(cx: &Cx) -> Result<Rc<Mining>> {
        Ok(Rc::new_cyclic(|me| Mining { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Mining> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn get_axe(cx: &Cx, player: Player) -> Result<i32> {
        let lvl: i32 = player.get_skills(cx)?.get_level(cx, skill::mining(cx)?.id(cx)?)?;
        {
            let mut i: i32 = 0;
            while i < formulae::mining_axe_ids(cx)?.len() {
                if player
                    .get_carried_items(cx)?
                    .get_equipment(cx)?
                    .has_catalog_id(cx, formulae::mining_axe_ids(cx)?.get(i)?)?
                {
                    return Ok(formulae::mining_axe_ids(cx)?.get(i)?);
                }
                if player.get_carried_items(cx)?.get_inventory(cx)?.count_id(
                    cx,
                    formulae::mining_axe_ids(cx)?.get(i)?,
                    Some(false),
                )? > 0
                {
                    if lvl >= formulae::mining_axe_lvls(cx)?.get(i)? {
                        return Ok(formulae::mining_axe_ids(cx)?.get(i)?);
                    }
                }
                i += 1;
            }
        }
        return Ok(-1);
    }
    pub async fn handle_mining_entry(
        &self,
        cx: &Cx,
        player: Player,
        object: GameObject,
        command: String,
    ) -> Result<()> {
        if object.get_id(cx)? == 269 {
            if fastrsc_java::string::equals_ignore_case(&command, "mine") {
                if player.get_carried_items(cx)?.has_catalog_id(cx, Mining::get_axe(cx, player)?, Some(false))? {
                    if get_current_level(cx, Some(player), skill::mining(cx)?.id(cx)?)? >= 50 {
                        player.message(cx, Some("you manage to dig a way through the rockslide"))?;
                        if player.get_x(cx)? <= 425 {
                            player.teleport(cx, 428, 438)?;
                        } else {
                            player.teleport(cx, 425, 438)?;
                        }
                    } else {
                        player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("You need a mining level of 50 to clear the rockslide"),
                        )?;
                    }
                } else {
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some("you need a pickaxe to clear the rockslide"),
                    )?;
                }
            } else if fastrsc_java::string::equals_ignore_case(&command, "prospect") {
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some("these rocks contain nothing interesting"),
                )?;
                player.player_server_message(cx, MessageType::QUEST, Some("they are just in the way"))?;
            }
        } else if object.get_id(cx)? == 770 {
            if player.get_carried_items(cx)?.has_catalog_id(cx, Mining::get_axe(cx, player)?, Some(false))? {
                mes(cx, &["you mine the rock"])?;
                delay(cx, 3).await?;
                mes(cx, &["and break of several large chunks"])?;
                delay(cx, 3).await?;
                give(cx, Some(player), ItemId::ROCKS.id(), 1)?;
            } else {
                player.message(cx, Some("you need a pickaxe to mine this rock"))?;
            }
        } else if object.get_id(cx)? == 1026 {
            // watchtower - rock of dalgroth
            if fastrsc_java::string::equals_ignore_case(&command, "mine") {
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::WATCHTOWER)? == 9 {
                    if !player.get_carried_items(cx)?.has_catalog_id(cx, Mining::get_axe(cx, player)?, Some(false))? {
                        player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("You need a pickaxe to mine the rock"),
                        )?;
                        return Ok(());
                    }
                    if get_current_level(cx, Some(player), skill::mining(cx)?.id(cx)?)? < 40 {
                        player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("You need a mining level of 40 to mine this crystal out"),
                        )?;
                        return Ok(());
                    }
                    if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::POWERING_CRYSTAL4.id(), None)? {
                        say(
                            cx,
                            Some(player),
                            None,
                            &["I already have this crystal", "There is no benefit to getting another"],
                        )
                        .await?;
                        return Ok(());
                    }
                    player.play_sound(cx, "mine")?;
                    // special bronze pick bubble for rock of dalgroth - see wiki
                    thinkbubble(cx, Some(Item::new(cx, ItemId::BRONZE_PICKAXE.id())?))?;
                    player.message(cx, Some("You have a swing at the rock!"))?;
                    player.player_server_message(cx, MessageType::QUEST, Some("You swing your pick at the rock..."))?;
                    player.message(cx, Some("A crack appears in the rock and you prize a crystal out"))?;
                    give(cx, Some(player), ItemId::POWERING_CRYSTAL4.id(), 1)?;
                } else {
                    say(
                        cx,
                        Some(player),
                        None,
                        &["I can't touch it...", "Perhaps it is linked with the shaman some way ?"],
                    )
                    .await?;
                }
            } else if fastrsc_java::string::equals_ignore_case(&command, "prospect") {
                player.play_sound(cx, "prospect")?;
                player.player_server_message(cx, MessageType::QUEST, Some("You examine the rock for ores..."))?;
                player.player_server_message(cx, MessageType::QUEST, Some("This rock contains a crystal!"))?;
            }
        } else {
            self.handle_mining(cx, object, player, player.click(cx)?).await?;
        }
        Ok(())
    }
    /// What prospecting finds the ore to be, a deliberate deviation (design §2, U225): Jagex's words, as the recordings show.
    pub fn prospected(cx: &Cx, ore_id: i32, name: String) -> Result<String> {
        match ItemId::get_by_id(cx, ore_id)? {
            ItemId::GOLD | ItemId::GOLD_FAMILYCREST => {
                return Ok("gold!".to_string());
            }
            ItemId::MITHRIL_ORE => {
                return Ok("mithril ore!".to_string());
            }
            ItemId::ADAMANTITE_ORE => {
                return Ok("adamantite ore!".to_string());
            }
            ItemId::RUNITE_ORE => {
                return Ok("runite ore!".to_string());
            }
            ItemId::SILVER => {
                return Ok("silver".to_string());
            }
            ItemId::ROCKS => {
                return Ok("unknown ores...".to_string());
            }
            _ => {
                return Ok(name.clone());
            }
        }
        #[allow(unreachable_code)]
        {
            unreachable!("Java's control flow does not reach here")
        }
    }
    /// The line for a gem found while mining, a deliberate deviation (design §2, U224): "an emerald", as the recordings
    /// show.
    pub fn found_gem(cx: &Cx, name: String) -> Result<String> {
        let found: String = text::replace_all(&fastrsc_java::string::to_lower_case(&name), "uncut", "")?;
        return Ok(format!(
            "You just found a{}{}!",
            (if text::index_of_char("aeiou", text::char_at(&found, 1)?) >= 0 {
                "n".to_string()
            } else {
                "".to_string()
            }),
            found
        ));
    }
    pub async fn handle_mining(&self, cx: &Cx, rock: GameObject, player: Player, click: i32) -> Result<()> {
        if !player.within_range(cx, rock, 1)? {
            return Ok(());
        }
        let def: Option<ObjectMiningDef> = player
            .get_world(cx)?
            .get_server(cx)?
            .get_entity_handler(cx)?
            .get_object_mining_def(cx, rock.get_id(cx)?)?;
        let axe_id: i32 = Mining::get_axe(cx, player)?;
        let mut repeat: i32 = 1;
        let mine_lvl: i32 = player.get_skills(cx)?.get_level(cx, skill::mining(cx)?.id(cx)?)?;
        let mine_xp: i32 = player.get_skills(cx)?.get_experience(cx, skill::mining(cx)?.id(cx)?)?;
        let mut reqlvl: i32 = 1;
        match ItemId::get_by_id(cx, axe_id)? {
            ItemId::IRON_PICKAXE => {
                repeat = 2;
            }
            ItemId::STEEL_PICKAXE => {
                repeat = 3;
                reqlvl = 6;
            }
            ItemId::MITHRIL_PICKAXE => {
                repeat = 5;
                reqlvl = 21;
            }
            ItemId::ADAMANTITE_PICKAXE => {
                repeat = 8;
                reqlvl = 31;
            }
            ItemId::RUNE_PICKAXE => {
                repeat = 12;
                reqlvl = 41;
            }
            _ => {}
        }
        if player.click(cx)? == 1 {
            player.play_sound(cx, "prospect")?;
            player.player_server_message(cx, MessageType::QUEST, Some("You examine the rock for ores..."))?;
            delay(cx, 3).await?;
            if rock.get_id(cx)? == 496 {
                // Tutorial Island rock handler
                mes(
                    cx,
                    &[
                        format!(
                            "This rock contains {}",
                            nn(&Item::new(cx, nn(&def)?.get_ore_id(cx)?)?.get_def(cx, player.get_world(cx)?)?)?
                                .get_name(cx)?
                        )
                        .as_str(),
                        "Sometimes you won't find the ore but trying again may find it",
                        "If a rock contains a high level ore",
                        "You will not find it until you increase your mining level",
                    ],
                )?;
                if player.get_cache(cx)?.has_key(cx, Some("tutorial"))?
                    && (player.get_cache(cx)?.get_int(cx, "tutorial")? == 49)
                {
                    player.get_cache(cx)?.set(cx, "tutorial", 50)?;
                }
            } else {
                if def.is_none() || (nn(&def)?.get_respawn_time(cx)? < 1) {
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some("You fail to find anything interesting"),
                    )?;
                } else {
                    // Before the fatigue system (13 November 2002) it was possible to fail prospecting
                    // which could happen based on "some chance" when the player had the level to mine the rock
                    // and always failed when the player did not meet the level to mine the rock
                    // here we set it as config option
                    if player.get_config(cx)?.can_prospect_fail(cx)?
                        && ((data_conversions::random(cx, 0, 3)? != 1) || (reqlvl > mine_lvl))
                    {
                        player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("You fail to find any ore in the rock"),
                        )?;
                    } else {
                        player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some(&format!(
                                "This rock contains {}",
                                Mining::prospected(
                                    cx,
                                    nn(&def)?.get_ore_id(cx)?,
                                    nn(&Item::new(cx, nn(&def)?.get_ore_id(cx)?)?
                                        .get_def(cx, player.get_world(cx)?)?)?
                                    .get_name(cx)?
                                )?
                            )),
                        )?;
                    }
                }
            }
            return Ok(());
        }
        if (axe_id < 0) || (reqlvl > mine_lvl) {
            mes(cx, &["You need a pickaxe to mine this rock"])?;
            delay(cx, 3).await?;
            mes(cx, &["You do not have a pickaxe which you have the mining level to use"])?;
            delay(cx, 3).await?;
            return Ok(());
        }
        // Family Crest's gold rock gives no ore before Boot has told of it (stage 6), the pickaxe shown, and is mined from
        // then on and once the quest is done, a deliberate deviation (design §2, U238).
        let crest_stage: i32 = player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::FAMILY_CREST)?;
        if (player.click(cx)? == 0)
            && ((def.is_none() || ((nn(&def)?.get_respawn_time(cx)? < 1) && (rock.get_id(cx)? != 496)))
                || (((rock.get_id(cx)? == Mining::FAMILY_CREST_GOLD_ROCK) && (crest_stage >= 0)) && (crest_stage < 6)))
        {
            player.play_sound(cx, "mine")?;
            // An empty rock shows no pickaxe, a deliberate deviation (design §2, U236): the sound, the two lines and the
            // wait are as they were. A rock with a definition keeps it, as Jagex's Family Crest gold rock did before the
            // quest let it be mined.
            if def.is_some() {
                let pick_bubble_id: i32 = if player.get_client_limitations(cx)?.supports_typed_pickaxes(cx)? {
                    ItemId::IRON_PICKAXE.id()
                } else {
                    ItemId::BRONZE_PICKAXE.id()
                };
                thinkbubble(cx, Some(Item::new(cx, pick_bubble_id)?))?; // authentic to only show the original pickaxe sprite
            }
            player.player_server_message(cx, MessageType::QUEST, Some("You swing your pick at the rock..."))?;
            delay(cx, 3).await?;
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some("There is currently no ore available in this rock"),
            )?;
            return Ok(());
        }
        if (nn(&config(cx)?)?.stop_skilling_fatigued(cx)? >= 1)
            && (player.get_fatigue(cx)? >= player.max_fatigue(cx)?)
        {
            // authentically on fatigued, shows pickaxe that would have been used
            thinkbubble(cx, Some(Item::new(cx, axe_id)?))?;
            player.player_server_message(cx, MessageType::QUEST, Some("You are too tired to mine this rock"))?;
            return Ok(());
        }
        if (rock.get_id(cx)? == 496) && (mine_xp >= 210) {
            player.message(cx, Some("Thats enough mining for now"))?;
            return Ok(());
        }
        if nn(&config(cx)?)?.batch_progression(cx)? {
            repeat = formulae::get_repeat_times(cx, player, skill::mining(cx)?.id(cx)?)?;
        }
        startbatch(cx, repeat)?;
        self.batch_mining(cx, player, rock, def, axe_id, mine_lvl).await?;
        Ok(())
    }
    pub async fn batch_mining(
        &self,
        cx: &Cx,
        player: Player,
        rock: GameObject,
        def: Option<ObjectMiningDef>,
        axe_id: i32,
        mine_lvl: i32,
    ) -> Result<()> {
        player.play_sound(cx, "mine")?;
        let pick_bubble_id: i32 = if player.get_client_limitations(cx)?.supports_typed_pickaxes(cx)? {
            ItemId::IRON_PICKAXE.id()
        } else {
            ItemId::BRONZE_PICKAXE.id()
        };
        thinkbubble(cx, Some(Item::new(cx, pick_bubble_id)?))?; // authentic to only show the original pickaxe sprite
        player.player_server_message(cx, MessageType::QUEST, Some("You swing your pick at the rock..."))?;
        delay(cx, 3).await?;
        let ore: Item = Item::new(cx, nn(&def)?.get_ore_id(cx)?)?;
        if nn(&config(cx)?)?.want_fatigue(cx)? {
            if (nn(&config(cx)?)?.stop_skilling_fatigued(cx)? >= 1)
                && (player.get_fatigue(cx)? >= player.max_fatigue(cx)?)
            {
                // authentically on fatigued, shows pickaxe that would have been used
                thinkbubble(cx, Some(Item::new(cx, axe_id)?))?;
                player.player_server_message(cx, MessageType::QUEST, Some("You are too tired to mine this rock"))?;
                return Ok(());
            }
        }
        // Jagex's gem table: drawn first on every swing, whatever the level, the ore's roll left undrawn on a hit, its
        // nothing a slip that ends the batch, a deliberate deviation (design §2, U232).
        let mut found: i32 = 0;
        {
            let scope: Scope = rng::scope(cx, streams::mining_gem(cx)?, Some(player.into()))?;
            let caught3: Result<()> = async {
                let gems: Option<Random> = data_conversions::get_random(cx)?;
                found = if Mining::gem_swing(
                    cx,
                    gems,
                    player
                        .get_carried_items(cx)?
                        .get_equipment(cx)?
                        .has_equipped(cx, ItemId::CHARGED_DRAGONSTONE_AMULET.id())?,
                )? {
                    Mining::jagex_gem(cx, gems)?
                } else {
                    -1
                };
                Ok(())
            }
            .await;
            scope.close(cx)?;
            let rethrown = caught3;
            rethrown?;
        }
        if found == Mining::SLIP {
            player.player_server_message(cx, MessageType::QUEST, Some("You slip and fail to hit the rock"))?;
            return Ok(());
        }
        if (found >= 0)
            || (self.get_ore(cx, def, player.get_skills(cx)?.get_level(cx, skill::mining(cx)?.id(cx)?)?, axe_id)?
                && (mine_lvl >= nn(&def)?.get_req_level(cx)?))
        {
            if found >= 0 {
                player.play_sound(cx, "foundgem")?;
                let gem: Item = Item::new_i32_i32(cx, found, 1)?;
                let _ = player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(gem))?;
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some(&Mining::found_gem(cx, nn(&gem.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?)?),
                )?;
                return Ok(());
            } else {
                let obj: Option<GameObject> = nn(&player.get_view_area(cx)?)?.get_game_object(
                    cx,
                    rock.get_id(cx)?,
                    rock.get_x(cx)?,
                    rock.get_y(cx)?,
                )?;
                if (!player.get_config(cx)?.shared_gathering_resources(cx)?) || obj.is_some() {
                    // Successful mining attempt
                    // It is authentic to allow multiple players to get the rock if they have already started mining it.
                    // In retro mechanic, if other player had depleted it you would not get it
                    // In both cases if there is no ore in the rock, there will be no retry
                    if skill_capes::should_activate(cx, player, ItemId::MINING_CAPE)? {
                        thinkbubble(cx, Some(Item::new_i32_i32(cx, ItemId::MINING_CAPE.id(), 1)?))?;
                        player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some(&format!(
                                "You manage to obtain two {}",
                                fastrsc_java::string::to_lower_case(
                                    &nn(&ore.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?
                                )
                            )),
                        )?;
                        if (ore.get_catalog_id(cx)? == ItemId::CLAY.id())
                            && enchanted_crowns::should_activate(cx, player, ItemId::CROWN_OF_DEW)?
                        {
                            player.player_server_message(
                                cx,
                                MessageType::QUEST,
                                Some("Your crown shines and the clay softens"),
                            )?;
                            give(cx, Some(player), ItemId::SOFT_CLAY.id(), 1)?;
                            enchanted_crowns::use_charge(cx, player, ItemId::CROWN_OF_DEW)?;
                        } else {
                            give(cx, Some(player), ore.get_catalog_id(cx)?, 1)?;
                        }
                        player.inc_exp(cx, skill::mining(cx)?.id(cx)?, nn(&def)?.get_exp(cx)? * 2, true)?;
                        give(cx, Some(player), ore.get_catalog_id(cx)?, 1)?;
                    } else {
                        if (ore.get_catalog_id(cx)? == ItemId::CLAY.id())
                            && enchanted_crowns::should_activate(cx, player, ItemId::CROWN_OF_DEW)?
                        {
                            player.player_server_message(
                                cx,
                                MessageType::QUEST,
                                Some("Your crown shines and the clay softens"),
                            )?;
                            let _ = player
                                .get_carried_items(cx)?
                                .get_inventory(cx)?
                                .add(cx, Some(Item::new_i32_i32(cx, ItemId::SOFT_CLAY.id(), 1)?))?;
                            enchanted_crowns::use_charge(cx, player, ItemId::CROWN_OF_DEW)?;
                        } else {
                            let _ = player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(ore))?;
                        }
                        player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some(&format!(
                                "You manage to obtain some {}",
                                fastrsc_java::string::to_lower_case(
                                    &nn(&ore.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?
                                )
                            )),
                        )?;
                        player.inc_exp(cx, skill::mining(cx)?.id(cx)?, nn(&def)?.get_exp(cx)?, true)?;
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
                                    ore.get_catalog_id(cx)?,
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
                } else {
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some("You only succeed in scratching the rock"),
                    )?;
                }
                if ((rock.get_id(cx)? == 496) && player.get_cache(cx)?.has_key(cx, Some("tutorial"))?)
                    && (player.get_cache(cx)?.get_int(cx, "tutorial")? == 51)
                {
                    player.get_cache(cx)?.set(cx, "tutorial", 52)?;
                }
                if (!nn(&config(cx)?)?.mining_rocks_extended(cx)?)
                    || (data_conversions::random(cx, 1, 100)? <= nn(&def)?.get_depletion(cx)?)
                {
                    if nn(&def)?.get_respawn_time(cx)? > 0 {
                        changeloc(
                            cx,
                            Some(rock),
                            Mining::empty_ms(
                                cx,
                                rock.get_id(cx)?,
                                nn(&def)?.get_respawn_time(cx)?,
                                player.get_world(cx)?.count_players(cx)?,
                            )?,
                            SceneryId::ROCK_GENERIC.id(),
                        )?;
                    }
                    return Ok(());
                }
            }
        } else {
            if rock.get_id(cx)? == 496 {
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some("You fail to make any real impact on the rock"),
                )?;
            } else {
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some("You only succeed in scratching the rock"),
                )?;
                if !isbatchcomplete(cx)? {
                    let check_obj: Option<GameObject> = nn(&player.get_view_area(cx)?)?.get_game_object(
                        cx,
                        rock.get_id(cx)?,
                        rock.get_x(cx)?,
                        rock.get_y(cx)?,
                    )?;
                    if check_obj.is_none() {
                        return Ok(());
                    }
                }
            }
        }
        let obj: Option<GameObject> =
            nn(&player.get_view_area(cx)?)?.get_game_object(cx, rock.get_id(cx)?, rock.get_x(cx)?, rock.get_y(cx)?)?;
        if obj.is_none() {
            // There is no more ore in the rock, end batch
            stopbatch(cx)?;
            return Ok(());
        }
        // Repeat
        updatebatch(cx)?;
        let custom_batch: bool = nn(&config(cx)?)?.batch_progression(cx)?;
        if !isbatchcomplete(cx)? {
            if (!custom_batch) || (!ifinterrupted(cx)?) {
                Box::pin(self.batch_mining(cx, player, rock, def, axe_id, mine_lvl)).await?;
            }
        }
        Ok(())
    }
    /// The delay of the rock's respawn once it is emptied, in ms, a deliberate deviation (design §2, U235): on a world at
    /// Jagex's tick, a rock whose seconds are the data's stays empty Jagex's ticks, counted from the tick its emptying
    /// shows to the tick it shows again. The spawn is queued as an event of its own first, a tick more, so the delay is
    /// a tick less. Jagex's ticks are cut by the world's players at the emptying, in the form of Lost
    /// City's ~scale_by_playercount (player_count.rs2): base × (N − players) / N rounded down, the players counted up to
    /// N / 2, N the world's respawn_population (1,000, the recordings'; Lost City's is 4,000). Any other rock or world
    /// keeps the data's seconds.
    /// Either is then the world's rock_respawn_percent of itself, rounded down, Jagex's ticks at least one.
    pub fn empty_ms(cx: &Cx, rock_id: i32, seconds: i32, players: i32) -> Result<i32> {
        let c: Option<ServerConfiguration> = config(cx)?;
        let percent: i32 = nn(&c)?.rock_respawn_percent(cx)?;
        let ticks: i32 = Mining::jagex_empty_ticks(cx, rock_id, seconds)?;
        if (ticks > 0) && nn(&c)?.on_jagex_tick(cx)? {
            let scaled: i32 = Mining::by_population(cx, ticks, players, nn(&c)?.respawn_population(cx)?)?;
            return Ok((1.max((scaled * percent) / 100) - 1) * nn(&c)?.game_tick(cx)?);
        }
        return Ok(((nn(&c)?.scaled_game_ms(cx, (seconds as i64) * 1000_i64)? * (percent as i64)) / 100) as i32);
    }
    /// {@code ticks} cut by the population, as Lost City's ~scale_by_playercount (player_count.rs2:1-4): ticks × (N − players)
    /// / N rounded down, the players counted up to N / 2 (its 2,000 of 4,000); N 0 cuts nothing.
    pub fn by_population(cx: &Cx, ticks: i32, players: i32, population: i32) -> Result<i32> {
        if population == 0 {
            return Ok(ticks);
        }
        return Ok(
            (num::ldiv((ticks as i64) * ((population - players.min(population / 2)) as i64), population as i64)?)
                as i32,
        );
    }
    /// Jagex's ticks empty for the rock of that id whose ObjectMining.xml time is {@code seconds}; -1 for none.
    pub fn jagex_empty_ticks(cx: &Cx, rock_id: i32, seconds: i32) -> Result<i32> {
        let jagex: Option<Arr<i32>> = cx.statics::<MiningStatics>()?.jagex_empty_ticks.get().get(&rock_id);
        return Ok(if jagex.is_some() && (nn(&jagex)?.get(0)? == seconds) { nn(&jagex)?.get(1)? } else { -1 });
    }
    /// Whether a swing reaches the gem table: one U[0, 255], a hit on less than 1, or 4 with the charged dragonstone amulet
    /// worn, as the recordings' 71 hits (29 gems, 42 slips) in 16,624 swings and 17 (8, 9) in 929 show.
    pub fn gem_swing(cx: &Cx, gems: Option<Random>, dragonstone: bool) -> Result<bool> {
        return Ok(nn(&gems)?.next_int_i32(cx, 256)? < (if dragonstone { 4 } else { 1 }));
    }
    /// The gem table, a deliberate deviation (design §2, U232): one U[0, 127], a diamond on 0 and 1, a ruby on 2 to 9, an
    /// emerald on 10 to 25, a sapphire on 26 to 57 and {@link #SLIP} on 58 to 127, which the recordings' 24 sapphires, 8
    /// rubies, 5 emeralds and 51 slips fit.
    pub fn jagex_gem(cx: &Cx, gems: Option<Random>) -> Result<i32> {
        let rand: i32 = nn(&gems)?.next_int_i32(cx, 128)?;
        if rand < 2 {
            return Ok(ItemId::UNCUT_DIAMOND.id());
        } else if rand < 10 {
            return Ok(ItemId::UNCUT_RUBY.id());
        } else if rand < 26 {
            return Ok(ItemId::UNCUT_EMERALD.id());
        } else if rand < 58 {
            return Ok(ItemId::UNCUT_SAPPHIRE.id());
        } else {
            return Ok(Mining::SLIP);
        }
    }
    pub fn calc_axe_bonus(&self, cx: &Cx, axe_id: i32) -> Result<i32> {
        //If server doesn't use batching, pickaxe shouldn't improve gathering chance
        if !nn(&config(cx)?)?.batch_progression(cx)? {
            return Ok(0);
        }
        let mut bonus: i32 = 0;
        match ItemId::get_by_id(cx, axe_id)? {
            ItemId::BRONZE_PICKAXE => {
                bonus = 0;
            }
            ItemId::IRON_PICKAXE => {
                bonus = 1;
            }
            ItemId::STEEL_PICKAXE => {
                bonus = 2;
            }
            ItemId::MITHRIL_PICKAXE => {
                bonus = 4;
            }
            ItemId::ADAMANTITE_PICKAXE => {
                bonus = 8;
            }
            ItemId::RUNE_PICKAXE => {
                bonus = 16;
            }
            _ => {}
        }
        return Ok(bonus);
    }
    /// Should we can get an ore from the rock?
    pub fn get_ore(&self, cx: &Cx, def: Option<ObjectMiningDef>, mining_level: i32, axe_id: i32) -> Result<bool> {
        // Jagex's chance for the ores the recordings cover, a deliberate deviation (design §2, U210); the others, and the
        // custom batch with its pickaxe bonus, keep the ported roll.
        let curve: Option<Arr<i32>> = if nn(&config(cx)?)?.batch_progression(cx)? {
            None
        } else {
            Mining::jagex_curve(cx, nn(&def)?.get_ore_id(cx)?)?
        };
        if curve.is_none() {
            return Ok(formulae::calc_gathering_successful_legacy(
                cx,
                nn(&def)?.get_req_level(cx)?,
                mining_level,
                self.calc_axe_bonus(cx, axe_id)?,
            )?);
        }
        return Ok(Mining::jagex_swing(cx, curve.clone(), nn(&def)?.get_req_level(cx)?, mining_level)?);
    }
    /// Jagex's chance of an ore from a swing, as {low, high}: interp(low, high) of the current level, low and high the
    /// chances in 256ths at levels 1 and 99 (Formulae.java:369-373), whatever the pickaxe, which sets only the swings a
    /// click takes; Tourist Trap's jail rocks always give. Clay, coal, gold, mithril, adamantite and runite are Jagex's
    /// own numbers for its later game, which the recordings fit; copper and tin, for which Jagex gave none, the
    /// recordings' fit; silver, for which Jagex gave none either, the later game's wiki value. Null for iron, whose Jagex
    /// numbers the recordings reject, and blurite, which has none.
    pub fn jagex_curve(cx: &Cx, ore_id: i32) -> Result<Option<Arr<i32>>> {
        return Ok(match ItemId::get_by_id(cx, ore_id)? {
            ItemId::COPPER_ORE | ItemId::TIN_ORE => Some(arr![96, 350,]),
            ItemId::CLAY => Some(arr![128, 400,]),
            ItemId::COAL => Some(arr![16, 100,]),
            ItemId::GOLD | ItemId::GOLD_FAMILYCREST => Some(arr![7, 75,]),
            ItemId::SILVER => Some(arr![25, 200,]),
            ItemId::MITHRIL_ORE => Some(arr![4, 50,]),
            ItemId::ADAMANTITE_ORE => Some(arr![2, 25,]),
            ItemId::RUNITE_ORE => Some(arr![1, 18,]),
            ItemId::ROCKS => Some(arr![256, 256,]),
            _ => None,
        });
    }
    /// One U[1, 256], drawn first whatever the level as upstream's roll is (Formulae.java:332-343), against the curve.
    pub fn jagex_swing(cx: &Cx, curve: Option<Arr<i32>>, level_req: i32, mining_level: i32) -> Result<bool> {
        let roll: i32 = data_conversions::random(cx, 1, 256)?;
        return Ok((mining_level >= level_req)
            && ((roll as f64)
                <= (256.0
                    * formulae::interp(cx, nn(&curve)?.get(0)? as f64, nn(&curve)?.get(1)? as f64, mining_level)?)));
    }
}
impl OpLocTrigger for Mining {
    fn on_op_loc<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        object: GameObject,
        command: String,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (((command == "mine") || (command == "prospect")) && (object.get_id(cx)? != 588))
                && (object.get_id(cx)? != 1227)
            {
                if (command == "mine") && player.get_config(cx)?.gather_tool_on_scenery(cx)? {
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some("You need to use the pickaxe on the rock to mine it"),
                    )?;
                    return Ok(());
                }
                self.handle_mining_entry(cx, player, object, command.clone()).await?;
            }
            Ok(())
        })
    }
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok(
            (((command == "mine") || (command == "prospect")) && (obj.get_id(cx)? != 588)) && (obj.get_id(cx)? != 1227)
        );
    }
}
impl UseLocTrigger for Mining {
    fn on_use_loc<'a>(&'a self, cx: &'a Cx, player: Player, object: GameObject, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let def: Option<GameObjectDef> = player
                .get_world(cx)?
                .get_server(cx)?
                .get_entity_handler(cx)?
                .get_game_object_def(cx, object.get_id(cx)?)?;
            if ((((in_array(cx, item.get_catalog_id(cx)?, Some(formulae::mining_axe_ids(cx)?))?
                && (player.get_config(cx)?.gather_tool_on_scenery(cx)?
                    || (!player.get_client_limitations(cx)?.supports_click_mine(cx)?)))
                && def.is_some())
                && fastrsc_java::string::equals_ignore_case(&nn(&nn(&def)?.command1(cx)?)?, "mine"))
                && (object.get_id(cx)? != 588))
                && (object.get_id(cx)? != 1227)
            {
                player.set_click(cx, 0)?;
                self.handle_mining_entry(cx, player, object, "mine".to_string()).await?;
            }
            Ok(())
        })
    }
    fn block_use_loc(&self, cx: &Cx, player: Player, obj: GameObject, item: Item) -> Result<bool> {
        let def: Option<GameObjectDef> =
            player.get_world(cx)?.get_server(cx)?.get_entity_handler(cx)?.get_game_object_def(cx, obj.get_id(cx)?)?;
        return Ok((((((in_array(cx, item.get_catalog_id(cx)?, Some(formulae::mining_axe_ids(cx)?))?
            && (player.get_config(cx)?.gather_tool_on_scenery(cx)?
                || (!player.get_client_limitations(cx)?.supports_click_mine(cx)?)))
            && def.is_some())
            && fastrsc_java::string::equals_ignore_case(&nn(&nn(&def)?.command1(cx)?)?, "mine"))
            && (obj.get_id(cx)? != 588))
            && (obj.get_id(cx)? != 1227)));
    }
}
