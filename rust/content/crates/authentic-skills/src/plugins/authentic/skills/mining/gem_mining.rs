// Translated from fastrsc/content/plugins/authentic/skills/mining/GemMining.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::scenery_id::SceneryId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::content::enchanted_crowns;
use fastrsc_content_api::api::external::object_mining_def::ObjectMiningDef;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::ground_item::GroundItem;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::changeloc;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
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
use fastrsc_content_common::plugins::authentic::skills::mining::mining::Mining;

pub struct GemMining {
    me: Weak<GemMining>,
}
impl GemMining {
    pub const GEM_ROCK: i32 = 588;
    pub const GEM_WEIGHTS_WITHOUT_DRAGONSTONE: &'static [i32] = &[64, 32, 16, 8, 3, 3, 2];
    pub const GEM_WEIGHTS_WITH_DRAGONSTONE: &'static [i32] = &[60, 30, 15, 9, 5, 5, 4];
    pub const GEM_IDS: &'static [i32] = &[
        ItemId::UNCUT_OPAL.id(),
        ItemId::UNCUT_JADE.id(),
        ItemId::UNCUT_RED_TOPAZ.id(),
        ItemId::UNCUT_SAPPHIRE.id(),
        ItemId::UNCUT_EMERALD.id(),
        ItemId::UNCUT_RUBY.id(),
        ItemId::UNCUT_DIAMOND.id(),
    ];
    pub fn new(cx: &Cx) -> Result<Rc<GemMining>> {
        Ok(Rc::new_cyclic(|me| GemMining { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<GemMining> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn handle_gem_rock_mining(&self, cx: &Cx, obj: GameObject, player: Player, click: i32) -> Result<()> {
        let def: Option<ObjectMiningDef> =
            player.get_world(cx)?.get_server(cx)?.get_entity_handler(cx)?.get_object_mining_def(cx, obj.get_id(cx)?)?;
        let axe_id: i32 = Mining::get_axe(cx, player)?;
        let mine_lvl: i32 = player.get_skills(cx)?.get_level(cx, skill::mining(cx)?.id(cx)?)?;
        let mut repeat: i32 = 1;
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
        /*if (player.isBusy()) {
            return;
        }*/
        if !player.within_range(cx, obj, 1)? {
            return Ok(());
        }
        if player.click(cx)? == 1 {
            player.play_sound(cx, "prospect")?;
            player.player_server_message(cx, MessageType::QUEST, Some("You examine the rock for ores..."))?;
            delay(cx, 3).await?;
            if obj.get_id(cx)? != GemMining::GEM_ROCK {
                player.player_server_message(cx, MessageType::QUEST, Some("You fail to find anything interesting"))?;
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
                    player.player_server_message(cx, MessageType::QUEST, Some("This rock contains gems"))?;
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
        if (player.click(cx)? == 0) && (obj.get_id(cx)? != GemMining::GEM_ROCK) {
            player.play_sound(cx, "mine")?;
            let pick_bubble_id: i32 = if player.get_client_limitations(cx)?.supports_typed_pickaxes(cx)? {
                ItemId::IRON_PICKAXE.id()
            } else {
                ItemId::BRONZE_PICKAXE.id()
            };
            thinkbubble(cx, Some(Item::new(cx, pick_bubble_id)?))?; // authentic to only show the original pickaxe sprite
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
        if nn(&config(cx)?)?.batch_progression(cx)? {
            repeat = formulae::get_repeat_times(cx, player, skill::mining(cx)?.id(cx)?)?;
        }
        startbatch(cx, repeat)?;
        self.batch_mining(cx, player, obj, axe_id, mine_lvl).await?;
        Ok(())
    }
    pub async fn batch_mining(
        &self,
        cx: &Cx,
        player: Player,
        obj: GameObject,
        axe_id: i32,
        mine_lvl: i32,
    ) -> Result<()> {
        player.play_sound(cx, "mine")?;
        let pick_bubble_id: i32 = if player.get_client_limitations(cx)?.supports_typed_pickaxes(cx)? {
            ItemId::IRON_PICKAXE.id()
        } else {
            ItemId::BRONZE_PICKAXE.id()
        };
        thinkbubble(cx, Some(Item::new(cx, pick_bubble_id)?))?;
        player.player_server_message(cx, MessageType::QUEST, Some("You have a swing at the rock!"))?;
        delay(cx, 3).await?;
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
        if self.get_gem(cx, player, 40, player.get_skills(cx)?.get_level(cx, skill::mining(cx)?.id(cx)?)?, axe_id)?
            && (mine_lvl >= 40)
        {
            // always 40 required mining.
            let gem: Item = Item::new_i32_i32(
                cx,
                self.get_gem_formula(
                    cx,
                    player
                        .get_carried_items(cx)?
                        .get_equipment(cx)?
                        .has_equipped(cx, ItemId::CHARGED_DRAGONSTONE_AMULET.id())?,
                )?,
                1,
            )?;
            //check if there is still gem at the rock
            let object: Option<GameObject> =
                nn(&player.get_view_area(cx)?)?.get_game_object(cx, obj.get_id(cx)?, obj.get_x(cx)?, obj.get_y(cx)?)?;
            if (!player.get_config(cx)?.shared_gathering_resources(cx)?) || object.is_some() {
                player.message(cx, self.mined_string(cx, gem.get_catalog_id(cx)?)?.as_deref())?;
                player.inc_exp(cx, skill::mining(cx)?.id(cx)?, 260, true)?; // always 65XP
                let _ = player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(gem))?;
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
                            gem.get_catalog_id(cx)?,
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
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some("You only succeed in scratching the rock"),
                )?;
            }
            if (!nn(&config(cx)?)?.mining_rocks_extended(cx)?) || (data_conversions::random(cx, 1, 100)? <= 39) {
                if object.is_some() && (nn(&object)?.get_id(cx)? == obj.get_id(cx)?) {
                    changeloc(
                        cx,
                        Some(obj),
                        nn(&config(cx)?)?.scaled_game_ms(cx, (120 * 1000) as i64)? as i32,
                        SceneryId::ROCK_GENERIC.id(),
                    )?; // 2 minute respawn time
                }
                return Ok(());
            }
        } else {
            player.player_server_message(cx, MessageType::QUEST, Some("You only succeed in scratching the rock"))?;
            if !isbatchcomplete(cx)? {
                let check_obj: Option<GameObject> = nn(&player.get_view_area(cx)?)?.get_game_object(
                    cx,
                    obj.get_id(cx)?,
                    obj.get_x(cx)?,
                    obj.get_y(cx)?,
                )?;
                if check_obj.is_none() {
                    return Ok(());
                }
            }
        }
        let obj_rock: Option<GameObject> =
            nn(&player.get_view_area(cx)?)?.get_game_object(cx, obj.get_id(cx)?, obj.get_x(cx)?, obj.get_y(cx)?)?;
        if obj_rock.is_none() {
            // There is no more ore in the rock, end batch
            stopbatch(cx)?;
            return Ok(());
        }
        // Repeat
        updatebatch(cx)?;
        let custom_batch: bool = nn(&config(cx)?)?.batch_progression(cx)?;
        if !isbatchcomplete(cx)? {
            if (!custom_batch) || (!ifinterrupted(cx)?) {
                Box::pin(self.batch_mining(cx, player, obj, axe_id, mine_lvl)).await?;
            }
        }
        Ok(())
    }
    pub fn calc_axe_bonus(&self, cx: &Cx, axe_id: i32) -> Result<i32> {
        // No evidence wielding different pickaxes gives a bonus, only more swings

        /*switch (axeId) {
            case BRONZE_PICKAXE:
                bonus = 0;
                break;
            case IRON_PICKAXE:
                bonus = 1;
                break;
            case STEEL_PICKAXE:
                bonus = 2;
                break;
            case MITHRIL_PICKAXE:
                bonus = 4;
                break;
            case ADAMANTITE_PICKAXE:
                bonus = 8;
                break;
            case RUNE_PICKAXE:
                bonus = 16;
                break;
        }*/
        return Ok(0);
    }
    pub fn get_gem(&self, cx: &Cx, player: Player, req: i32, mining_level: i32, axe_id: i32) -> Result<bool> {
        return Ok(formulae::calc_gathering_successful_legacy(
            cx,
            req,
            mining_level,
            self.calc_axe_bonus(cx, axe_id)?,
        )?);
    }
    /// Returns a gem ID
    pub fn get_gem_formula(&self, cx: &Cx, dragonstone_ammy: bool) -> Result<i32> {
        return Ok(if dragonstone_ammy {
            formulae::weighted_random_choice(
                cx,
                Arr::of(GemMining::GEM_IDS),
                Arr::of(GemMining::GEM_WEIGHTS_WITH_DRAGONSTONE),
            )?
        } else {
            formulae::weighted_random_choice(
                cx,
                Arr::of(GemMining::GEM_IDS),
                Arr::of(GemMining::GEM_WEIGHTS_WITHOUT_DRAGONSTONE),
            )?
        });
    }
    pub fn mined_string(&self, cx: &Cx, gem_id: i32) -> Result<Option<String>> {
        if gem_id == ItemId::UNCUT_OPAL.id() {
            return Ok(Some("You just mined an Opal!".to_string()));
        } else if gem_id == ItemId::UNCUT_JADE.id() {
            return Ok(Some("You just mined a piece of Jade!".to_string()));
        } else if gem_id == ItemId::UNCUT_RED_TOPAZ.id() {
            return Ok(Some("You just mined a Red Topaz!".to_string()));
        } else if gem_id == ItemId::UNCUT_SAPPHIRE.id() {
            return Ok(Some("You just found a sapphire!".to_string()));
        } else if gem_id == ItemId::UNCUT_EMERALD.id() {
            return Ok(Some("You just found an emerald!".to_string()));
        } else if gem_id == ItemId::UNCUT_RUBY.id() {
            return Ok(Some("You just found a ruby!".to_string()));
        } else if gem_id == ItemId::UNCUT_DIAMOND.id() {
            return Ok(Some("You just found a diamond!".to_string()));
        }
        return Ok(None);
    }
}
impl OpLocTrigger for GemMining {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok((obj.get_id(cx)? == GemMining::GEM_ROCK) && ((command == "mine") || (command == "prospect")));
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (obj.get_id(cx)? == GemMining::GEM_ROCK) && ((command == "mine") || (command == "prospect")) {
                if (command == "mine") && player.get_config(cx)?.gather_tool_on_scenery(cx)? {
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some("You need to use the pickaxe on the rock to mine it"),
                    )?;
                    return Ok(());
                }
                self.handle_gem_rock_mining(cx, obj, player, player.click(cx)?).await?;
            }
            Ok(())
        })
    }
}
impl UseLocTrigger for GemMining {
    fn on_use_loc<'a>(&'a self, cx: &'a Cx, player: Player, object: GameObject, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (in_array(cx, item.get_catalog_id(cx)?, Some(formulae::mining_axe_ids(cx)?))?
                && (player.get_config(cx)?.gather_tool_on_scenery(cx)?
                    || (!player.get_client_limitations(cx)?.supports_click_mine(cx)?)))
                && (object.get_id(cx)? == GemMining::GEM_ROCK)
            {
                player.set_click(cx, 0)?;
                self.handle_gem_rock_mining(cx, object, player, 0).await?;
            }
            Ok(())
        })
    }
    fn block_use_loc(&self, cx: &Cx, player: Player, obj: GameObject, item: Item) -> Result<bool> {
        return Ok(((in_array(cx, item.get_catalog_id(cx)?, Some(formulae::mining_axe_ids(cx)?))?
            && (player.get_config(cx)?.gather_tool_on_scenery(cx)?
                || (!player.get_client_limitations(cx)?.supports_click_mine(cx)?)))
            && (obj.get_id(cx)? == GemMining::GEM_ROCK)));
    }
}
