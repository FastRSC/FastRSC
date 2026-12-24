// Translated from fastrsc/content/plugins/authentic/skills/smithing/Smelting.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::scenery_id::SceneryId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::content::skill_capes;
use fastrsc_content_api::api::external::gauntlets::Gauntlets;
use fastrsc_content_api::api::external::item_definition::ItemDefinition;
use fastrsc_content_api::api::model::container::carried_items::CarriedItems;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::ground_item::GroundItem;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::point;
use fastrsc_content_api::api::model::world::world::World;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::get_current_level;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifinterrupted;
use fastrsc_content_api::api::plugins::functions::in_array_object_objects;
use fastrsc_content_api::api::plugins::functions::isbatchcomplete;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::startbatch;
use fastrsc_content_api::api::plugins::functions::thinkbubble;
use fastrsc_content_api::api::plugins::functions::updatebatch;
use fastrsc_content_api::api::plugins::triggers::use_loc_trigger::UseLocTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_java::format::Arg;

pub struct Smelting {
    me: Weak<Smelting>,
}
impl Smelting {
    pub const FURNACE: i32 = SceneryId::FURNACE.id();
    pub const LAVA_FURNACE: i32 = SceneryId::LAVA_FORGE.id();
    pub fn new(cx: &Cx) -> Result<Rc<Smelting>> {
        Ok(Rc::new_cyclic(|me| Smelting { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Smelting> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn handle_cannon_ball_smelting(&self, cx: &Cx, player: Player) -> Result<()> {
        if get_current_level(cx, Some(player), skill::smithing(cx)?.id(cx)?)? < 30 {
            player.message(cx, Some("You need at least level 30 smithing to make cannon balls"))?;
            return Ok(());
        }
        if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::DWARF_CANNON)? != (-1) {
            player.message(cx, Some("You need to complete the dwarf cannon quest"))?;
            return Ok(());
        }
        if nn(&config(cx)?)?.want_fatigue(cx)? {
            if (nn(&config(cx)?)?.stop_skilling_fatigued(cx)? >= 2)
                && (player.get_fatigue(cx)? >= player.max_fatigue(cx)?)
            {
                player.message(cx, Some("You are too tired to smelt a cannon ball"))?;
                return Ok(());
            }
        }
        if player.get_carried_items(cx)?.get_inventory(cx)?.count_id(cx, ItemId::STEEL_BAR.id(), Some(false))? < 1 {
            player.message(cx, Some("You have no steel bars left"))?;
            return Ok(());
        }
        thinkbubble(cx, Some(Item::new_i32_i32(cx, ItemId::MULTI_CANNON_BALL.id(), 1)?))?;
        let messagedelay: i32 = if nn(&config(cx)?)?.batch_progression(cx)? { 1 } else { 2 };
        mes(cx, &["you heat the steel bar into a liquid state"])?;
        delay(cx, messagedelay).await?;
        mes(cx, &["and pour it into your cannon ball mould"])?;
        delay(cx, messagedelay).await?;
        mes(cx, &["you then leave it to cool for a short while"])?;
        delay(cx, messagedelay).await?;
        // The steel bar may be gone by the end of the waits, a deliberate deviation (design §2, U179).
        if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::STEEL_BAR.id())?))? == ((-1) as i64) {
            return Ok(());
        }
        // If you are fatigued, you should still make the cannonball, it just
        // falls to the floor.
        if nn(&config(cx)?)?.want_fatigue(cx)? {
            if (nn(&config(cx)?)?.stop_skilling_fatigued(cx)? == 1)
                && (player.get_fatigue(cx)? >= player.max_fatigue(cx)?)
            {
                player.message(cx, Some("you are too tired to lift the ammo"))?;
                player.get_world(cx)?.register_item(
                    cx,
                    GroundItem::new(
                        cx,
                        player.get_world(cx)?,
                        ItemId::MULTI_CANNON_BALL.id(),
                        player.get_x(cx)?,
                        player.get_y(cx)?,
                        1,
                        Some(player),
                    )?,
                )?;
                return Ok(());
            }
        }
        player.inc_exp(cx, skill::smithing(cx)?.id(cx)?, 100, true)?;
        let _ = player
            .get_carried_items(cx)?
            .get_inventory(cx)?
            .add(cx, Some(Item::new(cx, ItemId::MULTI_CANNON_BALL.id())?))?;
        if player.get_carried_items(cx)?.get_equipment(cx)?.has_equipped(cx, ItemId::DWARVEN_RING.id())? {
            let _ = player.get_carried_items(cx)?.get_inventory(cx)?.add(
                cx,
                Some(Item::new_i32_i32(cx, ItemId::MULTI_CANNON_BALL.id(), nn(&config(cx)?)?.dwarven_ring_bonus(cx)?)?),
            )?;
            let mut charges: i32 = 0;
            if player.get_cache(cx)?.has_key(cx, Some("dwarvenring"))? {
                charges = player.get_cache(cx)?.get_int(cx, "dwarvenring")? + 1;
                if charges >= nn(&config(cx)?)?.dwarven_ring_uses(cx)? {
                    player.get_cache(cx)?.remove(cx, Some("dwarvenring"))?;
                    player.get_carried_items(cx)?.shatter(cx, Item::new(cx, ItemId::DWARVEN_RING.id())?)?;
                } else {
                    player.get_cache(cx)?.put(cx, "dwarvenring", Obj::from(charges))?;
                }
            } else {
                player.get_cache(cx)?.put(cx, "dwarvenring", Obj::from(1))?;
            }
        }
        player.message(cx, Some("it's very heavy"))?;
        // Repeat
        updatebatch(cx)?;
        if (!ifinterrupted(cx)?) && (!isbatchcomplete(cx)?) {
            player.message(cx, Some("you repeat the process"))?;
            delay_none(cx).await?;
            Box::pin(self.handle_cannon_ball_smelting(cx, player)).await?;
        }
        Ok(())
    }
    pub async fn handle_regular_smelting(&self, cx: &Cx, item: Item, player: Player, obj: GameObject) -> Result<()> {
        if !in_array_object_objects(
            cx,
            Obj::from(item.get_catalog_id(cx)?),
            &[
                Obj::from(Smelt::ADAMANTITE_ORE.get_id()),
                Obj::from(Smelt::COAL.get_id()),
                Obj::from(Smelt::COPPER_ORE.get_id()),
                Obj::from(Smelt::IRON_ORE.get_id()),
                Obj::from(Smelt::GOLD.get_id()),
                Obj::from(Smelt::MITHRIL_ORE.get_id()),
                Obj::from(Smelt::RUNITE_ORE.get_id()),
                Obj::from(Smelt::SILVER.get_id()),
                Obj::from(Smelt::TIN_ORE.get_id()),
                Obj::from(ItemId::GOLD_FAMILYCREST.id()),
            ],
        )? {
            player.message(cx, Some("Nothing interesting happens"))?;
            return Ok(());
        }
        let formatted_name: String = text::replace_all(
            &fastrsc_java::string::to_upper_case(&nn(&item.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?),
            " ",
            "_",
        )?;
        let mut smelt: Smelt;
        let ci: CarriedItems = player.get_carried_items(cx)?;
        if ((item.get_catalog_id(cx)? == Smelt::IRON_ORE.get_id())
            && (get_current_level(cx, Some(player), skill::smithing(cx)?.id(cx)?)? >= 30))
            && (ci.get_inventory(cx)?.count_id(cx, Smelt::COAL.get_id(), Some(false))? >= 2)
        {
            let coal_change: String = fastrsc_java::string::to_upper_case(
                &nn(&player
                    .get_world(cx)?
                    .get_server(cx)?
                    .get_entity_handler(cx)?
                    .get_item_def(cx, Smelt::COAL.get_id())?)?
                .get_name(cx)?,
            );
            smelt = Smelt::value_of(&coal_change)?;
        } else {
            smelt = Smelt::value_of(&formatted_name)?;
        }
        if !ci.get_inventory(cx)?.contains(cx, item)? {
            return Ok(());
        }
        if nn(&obj.get_location(cx)?)?.equals(cx, Obj::from(point::location(cx, 399, 840)?))? {
            // furnace in shilo village
            if ((nn(&player.get_location(cx)?)?.get_y(cx)? == 841) && (!player.within_range(cx, obj, 2)?))
                && (!player.within_range90_deg(cx, obj.into(), 2)?)
            {
                return Ok(());
            }
        } else {
            // some furnaces the player is 2 spaces away
            if (!player.within_range(cx, obj, 1)?) && (!player.within_range90_deg(cx, obj.into(), 2)?) {
                return Ok(());
            }
        }
        thinkbubble(cx, Some(item))?;
        if nn(&config(cx)?)?.want_fatigue(cx)? {
            if (nn(&config(cx)?)?.stop_skilling_fatigued(cx)? >= 2)
                && (player.get_fatigue(cx)? >= player.max_fatigue(cx)?)
            {
                player.message(cx, Some("You are too tired to smelt this ore"))?;
                return Ok(());
            }
        }
        if get_current_level(cx, Some(player), skill::smithing(cx)?.id(cx)?)? < smelt.get_required_level() {
            let smelt_or_work: String = if ((smelt.get_smelt_bar_id() == ItemId::SILVER_BAR.id())
                || (smelt.get_smelt_bar_id() == ItemId::GOLD_BAR.id()))
                || (smelt.get_smelt_bar_id() == ItemId::GOLD_BAR_FAMILYCREST.id())
            {
                "work ".to_string()
            } else {
                "smelt ".to_string()
            };
            let bar_def: Option<ItemDefinition> = player
                .get_world(cx)?
                .get_server(cx)?
                .get_entity_handler(cx)?
                .get_item_def(cx, smelt.get_smelt_bar_id())?;
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some(&text::format(
                    "You need to be at least level-%d smithing to %s %s",
                    &[
                        Arg::Int(smelt.get_required_level()),
                        Arg::Str(&smelt_or_work),
                        Arg::Str(&text::replace_all(
                            &fastrsc_java::string::to_lower_case(&nn(&bar_def)?.get_name(cx)?),
                            "bar",
                            "",
                        )?),
                    ],
                )?),
            )?;
            if smelt.get_smelt_bar_id() == ItemId::IRON_BAR.id() {
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some("Practice your smithing using tin and copper to make bronze"),
                )?;
            }
            return Ok(());
        }
        if (ci.get_inventory(cx)?.count_id(cx, smelt.get_req_ore_id(), Some(false))? < smelt.get_req_ore_amount())
            || ((ci.get_inventory(cx)?.count_id(cx, smelt.get_id(), Some(false))? < smelt.get_ore_amount())
                && (smelt.get_req_ore_amount() != (-1)))
        {
            if (smelt.get_id() == Smelt::TIN_ORE.get_id()) || (item.get_catalog_id(cx)? == Smelt::COPPER_ORE.get_id()) {
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some(&format!(
                        "You also need some {} to make bronze",
                        (if item.get_catalog_id(cx)? == Smelt::TIN_ORE.get_id() {
                            "copper".to_string()
                        } else {
                            "tin".to_string()
                        })
                    )),
                )?;
            } else if (smelt.get_id() == Smelt::COAL.get_id())
                && ((ci.get_inventory(cx)?.count_id(cx, Smelt::IRON_ORE.get_id(), Some(false))? < 1)
                    || (ci.get_inventory(cx)?.count_id(cx, Smelt::COAL.get_id(), Some(false))? <= 1))
            {
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some("You need 1 iron-ore and 2 coal to make steel"),
                )?;
            } else {
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some(&text::format(
                        "You need %d heaps of %s to smelt %s",
                        &[
                            Arg::Int(smelt.get_req_ore_amount()),
                            Arg::Str(&fastrsc_java::string::to_lower_case(
                                &nn(&player
                                    .get_world(cx)?
                                    .get_server(cx)?
                                    .get_entity_handler(cx)?
                                    .get_item_def(cx, smelt.get_req_ore_id())?)?
                                .get_name(cx)?,
                            )),
                            Arg::Str(&text::replace_all(
                                &fastrsc_java::string::to_lower_case(
                                    &nn(&item.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?,
                                ),
                                "ore",
                                "",
                            )?),
                        ],
                    )?),
                )?;
            }
            return Ok(());
        }
        let mut repeat: i32 = 1;
        if nn(&config(cx)?)?.batch_progression(cx)? {
            // repeat = Formulae.getRepeatTimes(player, Skill.SMITHING.id();
            let carried_ore: i32 =
                player.get_carried_items(cx)?.get_inventory(cx)?.count_id(cx, smelt.get_id(), Some(false))?;
            if smelt.get_req_ore_id() == (-1) {
                repeat = carried_ore;
            } else {
                repeat = carried_ore.min(num::idiv(
                    player.get_carried_items(cx)?.get_inventory(cx)?.count_id(
                        cx,
                        smelt.get_req_ore_id(),
                        Some(false),
                    )?,
                    smelt.requested_ore_amount(),
                )?);
            }
        }
        startbatch(cx, repeat)?;
        self.batch_smelt(cx, player, Some(item), smelt).await?;
        Ok(())
    }
    pub async fn batch_smelt(&self, cx: &Cx, player: Player, mut item: Option<Item>, mut smelt: Smelt) -> Result<()> {
        let ci: CarriedItems = player.get_carried_items(cx)?;
        item = ci
            .get_inventory(cx)?
            .get(cx, ci.get_inventory(cx)?.get_last_index_by_id(cx, nn(&item)?.get_catalog_id(cx)?, Some(false))?)?;
        if item.is_none() {
            return Ok(());
        }
        let bar_name: String = text::replace_all(
            &fastrsc_java::string::to_lower_case(
                &nn(&player
                    .get_world(cx)?
                    .get_server(cx)?
                    .get_entity_handler(cx)?
                    .get_item_def(cx, smelt.get_smelt_bar_id())?)?
                .get_name(cx)?,
            ),
            "bar",
            "",
        )?;
        player.player_server_message(
            cx,
            MessageType::QUEST,
            self.smelt_string(cx, player.get_world(cx)?, smelt, item)?.as_deref(),
        )?;
        delay(cx, 3).await?;
        if nn(&config(cx)?)?.want_fatigue(cx)? {
            if (nn(&config(cx)?)?.stop_skilling_fatigued(cx)? >= 2)
                && (player.get_fatigue(cx)? >= player.max_fatigue(cx)?)
            {
                player.message(cx, Some("You are too tired to smelt this ore"))?;
                return Ok(());
            }
        }
        if get_current_level(cx, Some(player), skill::smithing(cx)?.id(cx)?)? < smelt.get_required_level() {
            let smelt_or_work: String = if ((smelt.get_smelt_bar_id() == ItemId::SILVER_BAR.id())
                || (smelt.get_smelt_bar_id() == ItemId::GOLD_BAR.id()))
                || (smelt.get_smelt_bar_id() == ItemId::GOLD_BAR_FAMILYCREST.id())
            {
                "work ".to_string()
            } else {
                "smelt ".to_string()
            };
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some(&text::format(
                    "You need to be at least level-%d smithing to %s %s",
                    &[Arg::Int(smelt.get_required_level()), Arg::Str(&smelt_or_work), Arg::Str(&bar_name)],
                )?),
            )?;
            if smelt.get_smelt_bar_id() == ItemId::IRON_BAR.id() {
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some("Practice your smithing using tin and copper to make bronze"),
                )?;
            }
            return Ok(());
        }
        if (ci.get_inventory(cx)?.count_id(cx, smelt.get_req_ore_id(), Some(false))? < smelt.get_req_ore_amount())
            || ((ci.get_inventory(cx)?.count_id(cx, smelt.get_id(), Some(false))? < smelt.get_ore_amount())
                && (smelt.get_req_ore_amount() != (-1)))
        {
            if (smelt.get_id() == Smelt::COAL.get_id())
                && ((ci.get_inventory(cx)?.count_id(cx, Smelt::IRON_ORE.get_id(), Some(false))? < 1)
                    || (ci.get_inventory(cx)?.count_id(cx, Smelt::COAL.get_id(), Some(false))? <= 1))
            {
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some("You need 1 iron-ore and 2 coal to make steel"),
                )?;
                return Ok(());
            }
            if (smelt.get_id() == Smelt::TIN_ORE.get_id())
                || (nn(&item)?.get_catalog_id(cx)? == Smelt::COPPER_ORE.get_id())
            {
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some(&format!(
                        "You also need some {} to make bronze",
                        (if nn(&item)?.get_catalog_id(cx)? == Smelt::TIN_ORE.get_id() {
                            "copper".to_string()
                        } else {
                            "tin".to_string()
                        })
                    )),
                )?;
                return Ok(());
            } else {
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some(&text::format(
                        "You need %d heaps of %s to smelt %s",
                        &[
                            Arg::Int(smelt.get_req_ore_amount()),
                            Arg::Str(&fastrsc_java::string::to_lower_case(
                                &nn(&player
                                    .get_world(cx)?
                                    .get_server(cx)?
                                    .get_entity_handler(cx)?
                                    .get_item_def(cx, smelt.get_req_ore_id())?)?
                                .get_name(cx)?,
                            )),
                            Arg::Str(&text::replace_all(
                                &fastrsc_java::string::to_lower_case(
                                    &nn(&nn(&item)?.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?,
                                ),
                                "ore",
                                "",
                            )?),
                        ],
                    )?),
                )?;
                return Ok(());
            }
        }
        thinkbubble(cx, item)?;
        if ci.get_inventory(cx)?.count_id(cx, nn(&item)?.get_catalog_id(cx)?, Some(false))? > 0 {
            let mut skillcape: bool = false;
            if ((smelt.get_id() == ItemId::COAL.id()) || (smelt.get_req_ore_id() == ItemId::COAL.id()))
                && skill_capes::should_activate(cx, player, ItemId::SMITHING_CAPE)?
            {
                skillcape = true;
                player.message(cx, Some("You heat the furnace using half the usual amount of coal"))?;
            }
            if nn(&item)?.get_catalog_id(cx)? == ItemId::GOLD_FAMILYCREST.id() {
                let _ = ci.remove(cx, Some(Item::new(cx, ItemId::GOLD_FAMILYCREST.id())?))?;
            } else {
                let mut to_use: i32 = smelt.get_ore_amount();
                if skillcape && (smelt.get_id() == ItemId::COAL.id()) {
                    to_use = smelt.get_ore_amount() / 2;
                }
                {
                    let mut i: i32 = 0;
                    while i < to_use {
                        let _ = ci.remove(cx, Some(Item::new_i32_i32(cx, smelt.get_id(), 1)?))?;
                        i += 1;
                    }
                }
            }
            if smelt.get_req_ore_amount() > 0 {
                let mut to_use: i32 = smelt.get_req_ore_amount();
                if skillcape && (smelt.get_req_ore_id() == ItemId::COAL.id()) {
                    to_use = smelt.get_req_ore_amount() / 2;
                }
                {
                    let mut i: i32 = 0;
                    while i < to_use {
                        let _ = ci.remove(cx, Some(Item::new_i32_i32(cx, smelt.get_req_ore_id(), 1)?))?;
                        i += 1;
                    }
                }
            }
            if (smelt.get_id() == Smelt::IRON_ORE.get_id()) && (data_conversions::random(cx, 0, 1)? == 1) {
                if ci.get_equipment(cx)?.has_equipped(cx, ItemId::RING_OF_FORGING.id())? {
                    player.message(cx, Some("@or1@Your ring of forging shines brightly"))?;
                    give(cx, Some(player), smelt.get_smelt_bar_id(), 1)?;
                    if player.get_cache(cx)?.has_key(cx, Some("ringofforging"))? {
                        let ring_check: i32 = player.get_cache(cx)?.get_int(cx, "ringofforging")?;
                        if (ring_check + 1) == nn(&config(cx)?)?.ring_of_forging_uses(cx)? {
                            player.get_cache(cx)?.remove(cx, Some("ringofforging"))?;
                            ci.shatter(cx, Item::new(cx, ItemId::RING_OF_FORGING.id())?)?;
                        } else {
                            player.get_cache(cx)?.set(cx, "ringofforging", ring_check + 1)?;
                        }
                    } else {
                        player.get_cache(cx)?.put(cx, "ringofforging", Obj::from(1))?;
                        player.message(cx, Some("@or1@You start a new ring of forging"))?;
                    }
                } else {
                    player.message(cx, Some("The ore is too impure and you fail to refine it"))?;
                }
            } else {
                if nn(&item)?.get_catalog_id(cx)? == ItemId::GOLD_FAMILYCREST.id() {
                    give(cx, Some(player), ItemId::GOLD_BAR_FAMILYCREST.id(), 1)?;
                } else {
                    give(cx, Some(player), smelt.get_smelt_bar_id(), 1)?;
                }
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some(&format!("You retrieve a bar of {}", bar_name)),
                )?;
                /* Gauntlets of Goldsmithing provide an additional 23 experience when smelting gold ores **/
                let gauntlet_bonus: bool =
                    ci.get_equipment(cx)?.has_equipped(cx, ItemId::GAUNTLETS_OF_GOLDSMITHING.id())?
                        && (player.get_cache(cx)?.get_int(cx, "famcrest_gauntlets")? == Gauntlets::GOLDSMITHING.id());
                if gauntlet_bonus
                    && (Item::new(cx, smelt.get_smelt_bar_id())?.get_catalog_id(cx)? == ItemId::GOLD_BAR.id())
                {
                    player.inc_exp(cx, skill::smithing(cx)?.id(cx)?, smelt.get_xp() + 45, true)?;
                } else {
                    player.inc_exp(cx, skill::smithing(cx)?.id(cx)?, smelt.get_xp(), true)?;
                }
            }
            // Repeat
            updatebatch(cx)?;
            if (!ifinterrupted(cx)?) && (!isbatchcomplete(cx)?) {
                if ((nn(&item)?.get_catalog_id(cx)? == Smelt::IRON_ORE.get_id())
                    && (get_current_level(cx, Some(player), skill::smithing(cx)?.id(cx)?)? >= 30))
                    && (ci.get_inventory(cx)?.count_id(cx, Smelt::COAL.get_id(), Some(false))? >= 2)
                {
                    let coal_change: String = fastrsc_java::string::to_upper_case(
                        &nn(&player
                            .get_world(cx)?
                            .get_server(cx)?
                            .get_entity_handler(cx)?
                            .get_item_def(cx, Smelt::COAL.get_id())?)?
                        .get_name(cx)?,
                    );
                    smelt = Smelt::value_of(&coal_change)?;
                } else {
                    let formatted_name: String = text::replace_all(
                        &fastrsc_java::string::to_upper_case(
                            &nn(&nn(&item)?.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?,
                        ),
                        " ",
                        "_",
                    )?;
                    smelt = Smelt::value_of(&formatted_name)?;
                }
                Box::pin(self.batch_smelt(cx, player, item, smelt)).await?;
            }
        }
        Ok(())
    }
    pub fn smelt_string(&self, cx: &Cx, world: World, smelt: Smelt, item: Option<Item>) -> Result<Option<String>> {
        let mut message: Option<String> = None;
        if smelt.get_smelt_bar_id() == ItemId::BRONZE_BAR.id() {
            message = Some("You smelt the copper and tin together in the furnace".to_string());
        } else if ((smelt.get_smelt_bar_id() == ItemId::MITHRIL_BAR.id())
            || (smelt.get_smelt_bar_id() == ItemId::ADAMANTITE_BAR.id()))
            || (smelt.get_smelt_bar_id() == ItemId::RUNITE_BAR.id())
        {
            message = Some(format!(
                "You place the {} and {} heaps of {} into the furnace",
                text::replace_all(
                    &fastrsc_java::string::to_lower_case(&nn(&nn(&item)?.get_def(cx, world)?)?.get_name(cx)?),
                    " ore",
                    ""
                )?,
                smelt.get_req_ore_amount(),
                fastrsc_java::string::to_lower_case(
                    &nn(&world.get_server(cx)?.get_entity_handler(cx)?.get_item_def(cx, smelt.get_req_ore_id())?)?
                        .get_name(cx)?
                )
            ));
        } else if smelt.get_smelt_bar_id() == ItemId::STEEL_BAR.id() {
            message = Some("You place the iron and 2 heaps of coal into the furnace".to_string());
        } else if smelt.get_smelt_bar_id() == ItemId::IRON_BAR.id() {
            message = Some(format!(
                "You smelt the {} in the furnace",
                text::replace_all(
                    &fastrsc_java::string::to_lower_case(&nn(&nn(&item)?.get_def(cx, world)?)?.get_name(cx)?),
                    " ore",
                    ""
                )?
            ));
        } else if ((smelt.get_smelt_bar_id() == ItemId::SILVER_BAR.id())
            || (smelt.get_smelt_bar_id() == ItemId::GOLD_BAR.id()))
            || (smelt.get_smelt_bar_id() == ItemId::GOLD_BAR_FAMILYCREST.id())
        {
            message = Some(format!(
                "You place a lump of {} in the furnace",
                text::replace_all(
                    &fastrsc_java::string::to_lower_case(&nn(&nn(&item)?.get_def(cx, world)?)?.get_name(cx)?),
                    " ore",
                    ""
                )?
            ));
        }
        return Ok(message.clone());
    }
}
impl UseLocTrigger for Smelting {
    fn on_use_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (obj.get_id(cx)? == Smelting::FURNACE)
                && (!data_conversions::in_array(
                    cx,
                    Some(arr![
                        ItemId::GOLD_BAR.id(),
                        ItemId::SILVER_BAR.id(),
                        ItemId::SAND.id(),
                        ItemId::GOLD_BAR_FAMILYCREST.id(),
                    ]),
                    item.get_catalog_id(cx)?,
                )?)
            {
                if ((item.get_catalog_id(cx)? == ItemId::STEEL_BAR.id())
                    && player.get_world(cx)?.can_yield(cx, Item::new(cx, ItemId::MULTI_CANNON_BALL.id())?)?)
                    && player.get_config(cx)?.member_world(cx)?
                {
                    if player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::CANNON_AMMO_MOULD.id())? {
                        let mut repeat: i32 = 1;
                        if nn(&config(cx)?)?.batch_progression(cx)? {
                            repeat = player.get_carried_items(cx)?.get_inventory(cx)?.count_id(
                                cx,
                                item.get_catalog_id(cx)?,
                                Some(false),
                            )?;
                        }
                        startbatch(cx, repeat)?;
                        self.handle_cannon_ball_smelting(cx, player).await?;
                    } else {
                        // No mould
                        player.message(cx, Some("you heat the steel bar"))?;
                    }
                } else {
                    self.handle_regular_smelting(cx, item, player, obj).await?;
                }
            } else if obj.get_id(cx)? == Smelting::LAVA_FURNACE {
                let stage: i32 = if player.get_cache(cx)?.has_key(cx, Some("miniquest_dwarf_youth_rescue"))? {
                    player.get_cache(cx)?.get_int(cx, "miniquest_dwarf_youth_rescue")?
                } else {
                    -1
                };
                if stage != 2 {
                    player.message(cx, Some("You don't have permission to use this"))?;
                    return Ok(());
                }
                let mut amount: i32 = 0;
                if item.get_catalog_id(cx)? == ItemId::DRAGON_SWORD.id() {
                    amount = 1;
                } else if item.get_catalog_id(cx)? == ItemId::DRAGON_AXE.id() {
                    amount = 2;
                } else {
                    player.message(cx, Some("Nothing interesting happens"))?;
                    return Ok(());
                }
                if get_current_level(cx, Some(player), skill::smithing(cx)?.id(cx)?)? < 90 {
                    player.message(cx, Some("90 smithing is required to use this forge"))?;
                    return Ok(());
                }
                if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, item.get_catalog_id(cx)?)?))?
                    > ((-1) as i64)
                {
                    player.message(
                        cx,
                        Some(&format!(
                            "You smelt the {}...",
                            nn(&item.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?
                        )),
                    )?;
                    delay(cx, 5).await?;
                    player.message(
                        cx,
                        Some(&format!(
                            "And retrieve {} dragon bar{}",
                            amount,
                            (if amount > 1 { "s".to_string() } else { "".to_string() })
                        )),
                    )?;
                    give(cx, Some(player), ItemId::DRAGON_BAR.id(), amount)?;
                }
            }
            Ok(())
        })
    }
    fn block_use_loc(&self, cx: &Cx, player: Player, obj: GameObject, item: Item) -> Result<bool> {
        return Ok(((obj.get_id(cx)? == Smelting::FURNACE)
            && (!data_conversions::in_array(
                cx,
                Some(arr![
                    ItemId::GOLD_BAR.id(),
                    ItemId::SILVER_BAR.id(),
                    ItemId::SODA_ASH.id(),
                    ItemId::SAND.id(),
                    ItemId::GOLD_BAR_FAMILYCREST.id(),
                    ItemId::TREATED_HIDE.id(),
                ]),
                item.get_catalog_id(cx)?,
            )?))
            || ((obj.get_id(cx)? == Smelting::LAVA_FURNACE)
                && (item.get_catalog_id(cx)? != ItemId::TREATED_HIDE.id())));
    }
}
java_enum!(Smelt { COPPER_ORE, TIN_ORE, IRON_ORE, SILVER, GOLD, MITHRIL_ORE, ADAMANTITE_ORE, COAL, RUNITE_ORE });
impl Smelt {
    pub const fn id(self) -> i32 {
        match self {
            Smelt::COPPER_ORE => ItemId::COPPER_ORE.id(),
            Smelt::TIN_ORE => ItemId::TIN_ORE.id(),
            Smelt::IRON_ORE => ItemId::IRON_ORE.id(),
            Smelt::SILVER => ItemId::SILVER.id(),
            Smelt::GOLD => ItemId::GOLD.id(),
            Smelt::MITHRIL_ORE => ItemId::MITHRIL_ORE.id(),
            Smelt::ADAMANTITE_ORE => ItemId::ADAMANTITE_ORE.id(),
            Smelt::COAL => ItemId::COAL.id(),
            Smelt::RUNITE_ORE => ItemId::RUNITE_ORE.id(),
        }
    }
    pub const fn xp(self) -> i32 {
        match self {
            Smelt::COPPER_ORE => 25,
            Smelt::TIN_ORE => 25,
            Smelt::IRON_ORE => 50,
            Smelt::SILVER => 54,
            Smelt::GOLD => 90,
            Smelt::MITHRIL_ORE => 120,
            Smelt::ADAMANTITE_ORE => 150,
            Smelt::COAL => 70,
            Smelt::RUNITE_ORE => 200,
        }
    }
    pub const fn required_level(self) -> i32 {
        match self {
            Smelt::COPPER_ORE => 1,
            Smelt::TIN_ORE => 1,
            Smelt::IRON_ORE => 15,
            Smelt::SILVER => 20,
            Smelt::GOLD => 40,
            Smelt::MITHRIL_ORE => 50,
            Smelt::ADAMANTITE_ORE => 70,
            Smelt::COAL => 30,
            Smelt::RUNITE_ORE => 85,
        }
    }
    pub const fn ore_amount(self) -> i32 {
        match self {
            Smelt::COPPER_ORE => 1,
            Smelt::TIN_ORE => 1,
            Smelt::IRON_ORE => 1,
            Smelt::SILVER => 1,
            Smelt::GOLD => 1,
            Smelt::MITHRIL_ORE => 1,
            Smelt::ADAMANTITE_ORE => 1,
            Smelt::COAL => 2,
            Smelt::RUNITE_ORE => 1,
        }
    }
    pub const fn smelt_bar_id(self) -> i32 {
        match self {
            Smelt::COPPER_ORE => 169,
            Smelt::TIN_ORE => 169,
            Smelt::IRON_ORE => 170,
            Smelt::SILVER => 384,
            Smelt::GOLD => 172,
            Smelt::MITHRIL_ORE => 173,
            Smelt::ADAMANTITE_ORE => 174,
            Smelt::COAL => 171,
            Smelt::RUNITE_ORE => 408,
        }
    }
    pub const fn requested_ore_id(self) -> i32 {
        match self {
            Smelt::COPPER_ORE => 202,
            Smelt::TIN_ORE => 150,
            Smelt::IRON_ORE => -1,
            Smelt::SILVER => -1,
            Smelt::GOLD => -1,
            Smelt::MITHRIL_ORE => 155,
            Smelt::ADAMANTITE_ORE => 155,
            Smelt::COAL => 151,
            Smelt::RUNITE_ORE => 155,
        }
    }
    pub const fn requested_ore_amount(self) -> i32 {
        match self {
            Smelt::COPPER_ORE => 1,
            Smelt::TIN_ORE => 1,
            Smelt::IRON_ORE => -1,
            Smelt::SILVER => -1,
            Smelt::GOLD => -1,
            Smelt::MITHRIL_ORE => 4,
            Smelt::ADAMANTITE_ORE => 6,
            Smelt::COAL => 1,
            Smelt::RUNITE_ORE => 8,
        }
    }
    pub const fn get_id(self) -> i32 {
        self.id()
    }
    pub const fn get_xp(self) -> i32 {
        self.xp()
    }
    pub const fn get_required_level(self) -> i32 {
        self.required_level()
    }
    pub const fn get_ore_amount(self) -> i32 {
        self.ore_amount()
    }
    pub const fn get_smelt_bar_id(self) -> i32 {
        self.smelt_bar_id()
    }
    pub const fn get_req_ore_id(self) -> i32 {
        self.requested_ore_id()
    }
    pub const fn get_req_ore_amount(self) -> i32 {
        self.requested_ore_amount()
    }
}
