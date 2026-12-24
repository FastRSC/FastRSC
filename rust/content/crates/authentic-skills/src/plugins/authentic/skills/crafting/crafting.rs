// Translated from fastrsc/content/plugins/authentic/skills/crafting/Crafting.java by tools/content-tools (RustPort); not edited by hand.

use crate::plugins::authentic::skills::crafting::mould::Mould;
use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::scenery_id::SceneryId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::external::item_crafting_def::ItemCraftingDef;
use fastrsc_content_api::api::external::item_gem_def::ItemGemDef;
use fastrsc_content_api::api::model::container::carried_items::CarriedItems;
use fastrsc_content_api::api::model::container::inventory::Inventory;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::point;
use fastrsc_content_api::api::plugins::functions;
use fastrsc_content_api::api::plugins::functions::can_receive;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::get_current_level;
use fastrsc_content_api::api::plugins::functions::get_quest_stage_player_i32;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifheld;
use fastrsc_content_api::api::plugins::functions::ifinterrupted;
use fastrsc_content_api::api::plugins::functions::isbatchcomplete;
use fastrsc_content_api::api::plugins::functions::multi_player_strs;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::functions::startbatch;
use fastrsc_content_api::api::plugins::functions::thinkbubble;
use fastrsc_content_api::api::plugins::functions::updatebatch;
use fastrsc_content_api::api::plugins::triggers::use_inv_trigger::UseInvTrigger;
use fastrsc_content_api::api::plugins::triggers::use_loc_trigger::UseLocTrigger;
use fastrsc_content_api::api::server_configuration::ServerConfiguration;
use fastrsc_content_api::api::util::rsc::data_conversions;
use fastrsc_content_api::api::util::rsc::formulae;
use fastrsc_content_api::api::util::rsc::math_util;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
use fastrsc_content_api::ext::java::lang::system;
use fastrsc_content_api::ext::java::util::concurrent::atomic::atomic_reference::AtomicReference;
use fastrsc_content_api::ext::org::apache::commons::lang::string_utils;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

/// The static fields of `Crafting` that are no constants, one set per world.
pub struct CraftingStatics {
    pub gold_moulds: Field<Map<String, Rc<Mould>>>,
}
impl Statics for CraftingStatics {
    fn init(cx: &Cx) -> Result<Self> {
        #[allow(unused_mut)]
        let mut st_gold_moulds: Map<String, Rc<Mould>> = Map::linked()
            .with(
                Crafting::RING.to_string(),
                Mould::new(
                    cx,
                    "ring".to_string(),
                    ItemId::RING_MOULD.id(),
                    "You need a ring mould to make a gold ring".to_string(),
                )?,
            )
            .with(
                Crafting::NECKLACE.to_string(),
                Mould::new(
                    cx,
                    "Necklace".to_string(),
                    ItemId::NECKLACE_MOULD.id(),
                    "You need a necklace mould to make a gold necklace".to_string(),
                )?,
            )
            .with(
                Crafting::AMULET.to_string(),
                Mould::new(
                    cx,
                    "amulet".to_string(),
                    ItemId::AMULET_MOULD.id(),
                    "You need an amulet mould to make a gold amulet".to_string(),
                )?,
            )
            .with(
                Crafting::CROWN.to_string(),
                Mould::new(
                    cx,
                    "Crown".to_string(),
                    ItemId::CROWN_MOULD.id(),
                    "You need a crown mould to make a gold crown".to_string(),
                )?,
            );
        Ok(CraftingStatics { gold_moulds: Field::new(st_gold_moulds) })
    }
}
pub struct Crafting {
    me: Weak<Crafting>,
    /// World instance
    pub gems_that_fail: Field<Arr<i32>>,
    pub items_furnance: Field<Arr<i32>>,
    pub items_oven: Field<Arr<i32>>,
}
impl Crafting {
    pub const RING: &'static str = "ring";
    pub const NECKLACE: &'static str = "Necklace";
    pub const AMULET: &'static str = "amulet";
    pub const CROWN: &'static str = "Crown";
    pub const GOLD: &'static str = "Gold";
    pub const SAPPHIRE: &'static str = "Sapphire";
    pub const EMERALD: &'static str = "Emerald";
    pub const RUBY: &'static str = "Ruby";
    pub const DIAMOND: &'static str = "Diamond";
    pub const DRAGONSTONE: &'static str = "Dragonstone";
    pub const OPAL: &'static str = "Opal";
    pub const DRAGONSTONE_2: &'static str = "dragonstone";
    pub const SILVER_MOULDS: &'static [i32] = &[ItemId::HOLY_SYMBOL_MOULD.id(), ItemId::UNHOLY_SYMBOL_MOULD.id()];
    pub const GEMS: &'static [i32] = &[
        ItemId::NOTHING.id(),
        ItemId::SAPPHIRE.id(),
        ItemId::EMERALD.id(),
        ItemId::RUBY.id(),
        ItemId::DIAMOND.id(),
        ItemId::DRAGONSTONE.id(),
        ItemId::OPAL.id(),
    ];
    pub fn new(cx: &Cx) -> Result<Rc<Crafting>> {
        #[allow(unused_mut)]
        let mut this_gems_that_fail: Arr<i32> =
            arr![ItemId::UNCUT_RED_TOPAZ.id(), ItemId::UNCUT_JADE.id(), ItemId::UNCUT_OPAL.id(),];
        #[allow(unused_mut)]
        let mut this_items_furnance: Arr<i32> = arr![
            ItemId::SILVER_BAR.id(),
            ItemId::GOLD_BAR.id(),
            ItemId::SODA_ASH.id(),
            ItemId::SAND.id(),
            ItemId::GOLD_BAR_FAMILYCREST.id(),
        ];
        #[allow(unused_mut)]
        let mut this_items_oven: Arr<i32> =
            arr![ItemId::UNFIRED_POT.id(), ItemId::UNFIRED_PIE_DISH.id(), ItemId::UNFIRED_BOWL.id(),];
        Ok(Rc::new_cyclic(|me| Crafting {
            me: me.clone(),
            gems_that_fail: Field::new(this_gems_that_fail),
            items_furnance: Field::new(this_items_furnance),
            items_oven: Field::new(this_items_oven),
        }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Crafting> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn make_teddy(&self, cx: &Cx, player: Player, inventory: Inventory, carried_items: CarriedItems) -> Result<()> {
        if (inventory.has_in_inventory(cx, ItemId::TEDDY_HEAD.id())?
            && inventory.has_in_inventory(cx, ItemId::TEDDY_BOTTOM.id())?)
            && inventory.has_in_inventory(cx, ItemId::THREAD.id())?
        {
            if get_current_level(cx, Some(player), skill::crafting(cx)?.id(cx)?)? < 15 {
                player.message(cx, Some("You need level 15 crafting to fix the teddy"))?;
                return Ok(());
            }
            let stage: i32 = if player.get_cache(cx)?.has_key(cx, Some("miniquest_dwarf_youth_rescue"))? {
                player.get_cache(cx)?.get_int(cx, "miniquest_dwarf_youth_rescue")?
            } else {
                -1
            };
            if stage < 1 {
                player.message(cx, Some("I'd better get these parts back to the kid"))?;
                return Ok(());
            }
            let _ = carried_items.remove(cx, Some(Item::new(cx, ItemId::TEDDY_HEAD.id())?))?;
            let _ = carried_items.remove(cx, Some(Item::new(cx, ItemId::TEDDY_BOTTOM.id())?))?;
            let _ = carried_items.remove(cx, Some(Item::new(cx, ItemId::THREAD.id())?))?;
            let _ = carried_items.get_inventory(cx)?.add(cx, Some(Item::new(cx, ItemId::TEDDY.id())?))?;
            player.message(cx, Some("You stitch together the teddy parts"))?;
        } else {
            player.message(cx, Some("You need the two teddy halves and some thread"))?;
        }
        Ok(())
    }
    pub fn crafting_checks(&self, cx: &Cx, obj: GameObject, item: Item, player: Player) -> Result<bool> {
        // allowed item on crafting game objects
        if !self.crafting_type_checks(cx, obj, item, player)? {
            return Ok(false);
        }
        if item.get_item_status(cx)?.get_noted(cx)? {
            return Ok(false);
        }
        if nn(&obj.get_location(cx)?)?.equals(cx, Obj::from(point::location(cx, 399, 840)?))? {
            // furnace in shilo village
            if ((nn(&player.get_location(cx)?)?.get_y(cx)? == 841) && (!player.within_range(cx, obj, 2)?))
                && (!player.within_range90_deg(cx, obj.into(), 2)?)
            {
                return Ok(false);
            }
        } else {
            // some furnaces the player is 2 spaces away
            if (!player.within_range(cx, obj, 1)?) && (!player.within_range90_deg(cx, obj.into(), 2)?) {
                return Ok(false);
            }
        }
        if (item.get_catalog_id(cx)? == ItemId::SODA_ASH.id()) || (item.get_catalog_id(cx)? == ItemId::SAND.id()) {
            // Soda Ash or Sand (Glass)
            if player.get_carried_items(cx)?.get_inventory(cx)?.count_id(cx, ItemId::SODA_ASH.id(), Some(false))? < 1 {
                player.player_server_message(cx, MessageType::QUEST, Some("You need some soda ash to make glass"))?;
                return Ok(false);
            } else if player.get_carried_items(cx)?.get_inventory(cx)?.count_id(cx, ItemId::SAND.id(), Some(false))? < 1
            {
                player.player_server_message(cx, MessageType::QUEST, Some("You need some sand to make glass"))?;
                return Ok(false);
            }
        }
        return Ok(true);
    }
    pub fn crafting_type_checks(&self, cx: &Cx, obj: GameObject, item: Item, player: Player) -> Result<bool> {
        let furnace: bool = (obj.get_id(cx)? == SceneryId::FURNACE.id())
            || (obj.get_id(cx)? == SceneryId::FURNACE_UNDERGROUND_PASS.id());
        let furnace_item: bool =
            data_conversions::in_array(cx, Some(self.items_furnance.get()), item.get_catalog_id(cx)?)?;
        let jewelry_bar: bool = (item.get_catalog_id(cx)? == ItemId::SILVER_BAR.id())
            || (item.get_catalog_id(cx)? == ItemId::GOLD_BAR.id());
        let pottery_oven: bool = obj.get_id(cx)? == SceneryId::POTTERY_OVEN.id();
        let pottery_item: bool = data_conversions::in_array(cx, Some(self.items_oven.get()), item.get_catalog_id(cx)?)?;
        let pottery_wheel: bool = obj.get_id(cx)? == SceneryId::POTTERY_WHEEL.id();
        let soft_clay: bool = item.get_catalog_id(cx)? == ItemId::SOFT_CLAY.id();
        // Checks to make sure you're using the right item with the right object.
        return Ok(((furnace && furnace_item) || (pottery_oven && pottery_item)) || (pottery_wheel && soft_clay));
    }
    pub async fn begin_crafting(&self, cx: &Cx, item: Item, player: Player) -> Result<()> {
        if (item.get_catalog_id(cx)? == ItemId::SODA_ASH.id()) || (item.get_catalog_id(cx)? == ItemId::SAND.id()) {
            self.do_glass_making(cx, item, player).await?;
            return Ok(());
        } else if data_conversions::in_array(cx, Some(self.items_oven.get()), item.get_catalog_id(cx)?)? {
            self.do_pottery_firing(cx, item, player).await?;
            return Ok(());
        }
        player.player_server_message(cx, MessageType::QUEST, Some("what would you like to make"))?;
        let max_item_id: i32 = player.get_config(cx)?.restrict_item_id(cx)?;
        if (item.get_catalog_id(cx)? == ItemId::GOLD_BAR.id())
            || (item.get_catalog_id(cx)? == ItemId::GOLD_BAR_FAMILYCREST.id())
        {
            self.do_gold_jewelry(cx, item, player).await?;
        } else if item.get_catalog_id(cx)? == ItemId::SILVER_BAR.id() {
            self.do_silver_jewelry(cx, item, player).await?;
        } else if (item.get_catalog_id(cx)? == ItemId::SOFT_CLAY.id())
            && (math_util::max_unsigned(cx, max_item_id, ItemId::UNFIRED_POT.id())? == max_item_id)
        {
            self.do_pottery_molding(cx, item, player).await?;
        }
        Ok(())
    }
    pub async fn do_gold_jewelry(&self, cx: &Cx, gold_bar_item: Item, player: Player) -> Result<()> {
        let mut def: Option<ItemCraftingDef> = None;
        if player.get_config(cx)?.want_better_jewelry_crafting(cx)? {
            if (((!player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::CROWN_MOULD.id())?)
                && (!player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::AMULET_MOULD.id())?))
                && (!player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::NECKLACE_MOULD.id())?))
                && (!player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::RING_MOULD.id())?)
            {
                player.message(cx, Some("You need a mould to craft jewelry"))?;
                return Ok(());
            }
            def = self.get_desired_gold_crafting_auto_detection(cx, gold_bar_item, player).await?;
            if def.is_none() {
                // No definition found
                player.message(cx, Some("Nothing interesting happens"))?;
                return Ok(());
            }
        } else {
            def = self.get_desired_gold_crafting_authentic(cx, gold_bar_item, player).await?;
            if def.is_none() {
                return Ok(());
            }
        }
        if nn(&def)?.item_id(cx)? == ItemId::NOTHING.id() {
            // not an authentic message
            player.message(cx, Some("You have no reason to make that item."))?;
            return Ok(());
        }
        let mut repeat: i32 = 1;
        if nn(&config(cx)?)?.batch_progression(cx)? {
            if gold_bar_item.get_catalog_id(cx)? != ItemId::GOLD_BAR_FAMILYCREST.id() {
                // Perfect gold bars shouldn't be batched
                let mut most_that_could_be_made: i32 = 0;
                if nn(&def)?.get_req_gem(cx)? == ItemId::NOTHING.id() {
                    most_that_could_be_made = player.get_carried_items(cx)?.get_inventory(cx)?.count_id(
                        cx,
                        gold_bar_item.get_catalog_id(cx)?,
                        Some(false),
                    )?;
                } else {
                    most_that_could_be_made = player
                        .get_carried_items(cx)?
                        .get_inventory(cx)?
                        .count_id(cx, nn(&def)?.get_req_gem(cx)?, Some(false))?
                        .min(player.get_carried_items(cx)?.get_inventory(cx)?.count_id(
                            cx,
                            gold_bar_item.get_catalog_id(cx)?,
                            Some(false),
                        )?);
                }
                if most_that_could_be_made > 1 {
                    let how_many: i32 = multi_player_strs(
                        cx,
                        player,
                        &["Make all", "Make 1", "Make 3", "Make 5", "Make 10", "Make all but one"],
                    )
                    .await?;
                    match how_many {
                        1 => {
                            repeat = 1.min(most_that_could_be_made);
                        }
                        2 => {
                            repeat = 3.min(most_that_could_be_made);
                        }
                        3 => {
                            repeat = 5.min(most_that_could_be_made);
                        }
                        4 => {
                            repeat = 10.min(most_that_could_be_made);
                        }
                        5 => {
                            if most_that_could_be_made > 1 {
                                repeat = most_that_could_be_made - 1;
                            } else {
                                player.player_server_message(
                                    cx,
                                    MessageType::QUEST,
                                    Some("Okay, all done making zero of your item."),
                                )?;
                                return Ok(());
                            }
                        }
                        0 => {
                            repeat = most_that_could_be_made;
                        }
                        _ => {}
                    }
                } else {
                    repeat = 1.min(most_that_could_be_made);
                }
            }
        }
        startbatch(cx, repeat)?;
        self.batch_gold_jewelry(cx, player, gold_bar_item, def).await?;
        Ok(())
    }
    /* determine all possible jewelry that can be crafted by a player
      and display it to the user in a list ordered such that the highest xp products
      are at the top
    */
    pub async fn get_desired_gold_crafting_auto_detection(
        &self,
        cx: &Cx,
        item: Item,
        player: Player,
    ) -> Result<Option<ItemCraftingDef>> {
        let options: List<String> = List::new();
        let item_ids: List<i32> = List::new();
        if player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::CROWN_MOULD.id())? {
            if player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::DRAGONSTONE.id())? {
                options.add("Dragonstone crown".to_string());
                item_ids.add(ItemId::DRAGONSTONE_CROWN.id());
            }
            if player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::DIAMOND.id())? {
                options.add("Diamond crown".to_string());
                item_ids.add(ItemId::DIAMOND_CROWN.id());
            }
            if player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::RUBY.id())? {
                options.add("Ruby crown".to_string());
                item_ids.add(ItemId::RUBY_CROWN.id());
            }
            if player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::EMERALD.id())? {
                options.add("Emerald crown".to_string());
                item_ids.add(ItemId::EMERALD_CROWN.id());
            }
            if player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::SAPPHIRE.id())? {
                options.add("Sapphire crown".to_string());
                item_ids.add(ItemId::SAPPHIRE_CROWN.id());
            }
            options.add("Gold crown".to_string());
            item_ids.add(ItemId::GOLD_CROWN.id());
        }
        if player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::AMULET_MOULD.id())? {
            if player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::DRAGONSTONE.id())? {
                options.add("Dragonstone amulet".to_string());
                item_ids.add(ItemId::UNSTRUNG_DRAGONSTONE_AMULET.id());
            }
            if player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::DIAMOND.id())? {
                options.add("Diamond amulet".to_string());
                item_ids.add(ItemId::UNSTRUNG_DIAMOND_AMULET.id());
            }
            if player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::RUBY.id())? {
                options.add("Ruby amulet".to_string());
                item_ids.add(ItemId::UNSTRUNG_RUBY_AMULET.id());
            }
            if player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::EMERALD.id())? {
                options.add("Emerald amulet".to_string());
                item_ids.add(ItemId::UNSTRUNG_EMERALD_AMULET.id());
            }
            if player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::SAPPHIRE.id())? {
                options.add("Sapphire amulet".to_string());
                item_ids.add(ItemId::UNSTRUNG_SAPPHIRE_AMULET.id());
            }
            options.add("Gold amulet".to_string());
            item_ids.add(ItemId::UNSTRUNG_GOLD_AMULET.id());
        }
        if player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::NECKLACE_MOULD.id())? {
            if player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::DRAGONSTONE.id())? {
                options.add("Dragonstone necklace".to_string());
                item_ids.add(ItemId::DRAGONSTONE_NECKLACE.id());
            }
            if player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::DIAMOND.id())? {
                options.add("Diamond necklace".to_string());
                item_ids.add(ItemId::DIAMOND_NECKLACE.id());
            }
            if player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::RUBY.id())? {
                options.add("Ruby necklace".to_string());
                item_ids.add(ItemId::RUBY_NECKLACE.id());
            }
            if player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::EMERALD.id())? {
                options.add("Emerald necklace".to_string());
                item_ids.add(ItemId::EMERALD_NECKLACE.id());
            }
            if player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::SAPPHIRE.id())? {
                options.add("Sapphire necklace".to_string());
                item_ids.add(ItemId::SAPPHIRE_NECKLACE.id());
            }
            options.add("Gold necklace".to_string());
            item_ids.add(ItemId::GOLD_NECKLACE.id());
        }
        if player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::RING_MOULD.id())? {
            if player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::DRAGONSTONE.id())? {
                options.add("Dragonstone ring".to_string());
                item_ids.add(ItemId::DRAGONSTONE_RING.id());
            }
            if player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::DIAMOND.id())? {
                options.add("Diamond ring".to_string());
                item_ids.add(ItemId::DIAMOND_RING.id());
            }
            if player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::RUBY.id())? {
                options.add("Ruby ring".to_string());
                item_ids.add(ItemId::RUBY_RING.id());
            }
            if player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::EMERALD.id())? {
                options.add("Emerald ring".to_string());
                item_ids.add(ItemId::EMERALD_RING.id());
            }
            if player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::SAPPHIRE.id())? {
                options.add("Sapphire ring".to_string());
                item_ids.add(ItemId::SAPPHIRE_RING.id());
            }
            if player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::OPAL.id())? {
                options.add("Opal ring".to_string());
                item_ids.add(ItemId::OPAL_RING.id());
            }
            options.add("Gold ring".to_string());
            item_ids.add(ItemId::GOLD_RING.id());
        }
        thinkbubble(cx, Some(Item::new(cx, ItemId::GOLD_BAR.id())?))?; // bubble will be displayed after menu
        if options.size() == 0 {
            player.player_server_message(cx, MessageType::QUEST, Some("You do not have any moulds...!"))?;
            return Ok(None);
        }
        let final_options: Arr<Option<String>> =
            Arr::filled(options.size().min(player.get_client_limitations(cx)?.max_dialogue_options(cx)?), None)?;
        system::arraycopy(
            cx,
            Obj::from(options.to_array()),
            0,
            Obj::from(final_options.clone()),
            0,
            final_options.len().min(options.size()),
        )?;
        let menu: i32 = multi_player_strs(cx, player, &final_options.to_vec()).await?;
        if (menu < 0) || (menu > final_options.len()) {
            return Ok(None);
        }
        return Ok(player
            .get_world(cx)?
            .get_server(cx)?
            .get_entity_handler(cx)?
            .get_crafting_def(cx, item_ids.get(menu)?)?);
    }
    pub async fn get_desired_gold_crafting_authentic(
        &self,
        cx: &Cx,
        item: Item,
        player: Player,
    ) -> Result<Option<ItemCraftingDef>> {
        // select type
        let mut options: Arr<Option<String>>;
        if !nn(&config(cx)?)?.want_equipment_tab(cx)? {
            // TODO: this is not a very good way to detect other than Cabbage server config
            options = arr![
                Some(Crafting::RING.to_string()),
                Some(Crafting::NECKLACE.to_string()),
                Some(Crafting::AMULET.to_string()),
            ];
        } else {
            options = arr![
                Some(Crafting::RING.to_string()),
                Some(Crafting::NECKLACE.to_string()),
                Some(Crafting::AMULET.to_string()),
                Some(Crafting::CROWN.to_string()),
            ];
        }
        thinkbubble(cx, Some(Item::new(cx, ItemId::GOLD_BAR.id())?))?; // bubble will be displayed after menu
        let shape_selection: i32 = multi_player_strs(cx, player, &options.to_vec()).await?;
        if (shape_selection < 0) || (shape_selection > (options.len() - 1)) {
            return Ok(None);
        }
        let jewelry_shape: Option<String> = options.get(shape_selection)?;
        if !self.has_required_mould(cx, player, jewelry_shape.clone())? {
            return Ok(None);
        }
        let mut gem_used: bool = false;
        if !nn(&config(cx)?)?.want_equipment_tab(cx)? {
            // TODO: this is not a very good way to detect other than Cabbage server config
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some(&format!(
                    "Would you like to put a gem in the {}?",
                    fastrsc_java::string::to_lower_case(&nn(&jewelry_shape)?)
                )),
            )?;
            options = arr![Some("Yes".to_string()), Some("No".to_string()),];
            let gem_used_option: i32 = multi_player_strs(cx, player, &options.to_vec()).await?;
            if gem_used_option == (-1) {
                return Ok(None);
            }
            gem_used = gem_used_option == 0;
        }
        // select gem
        options = arr![
            Some(Crafting::SAPPHIRE.to_string()),
            Some(Crafting::EMERALD.to_string()),
            Some(Crafting::RUBY.to_string()),
            Some(Crafting::DIAMOND.to_string()),
        ];
        if nn(&config(cx)?)?.member_world(cx)? {
            if nn(&config(cx)?)?.want_equipment_tab(cx)? {
                // TODO: this is not a very good way to detect Cabbage server config
                options = arr![
                    Some(Crafting::GOLD.to_string()),
                    Some(Crafting::SAPPHIRE.to_string()),
                    Some(Crafting::EMERALD.to_string()),
                    Some(Crafting::RUBY.to_string()),
                    Some(Crafting::DIAMOND.to_string()),
                    Some(Crafting::DRAGONSTONE.to_string()),
                    Some(Crafting::OPAL.to_string()),
                ];
            } else {
                options = arr![
                    Some(Crafting::SAPPHIRE.to_string()),
                    Some(Crafting::EMERALD.to_string()),
                    Some(Crafting::RUBY.to_string()),
                    Some(Crafting::DIAMOND.to_string()),
                    Some(Crafting::DRAGONSTONE_2.to_string()),
                ];
                // Dragonstone should be capitalized only when making a Necklace
                if nn(&jewelry_shape)? == Crafting::NECKLACE {
                    options.set(4, Some(Crafting::DRAGONSTONE.to_string()))?;
                }
            }
        }
        let mut gem: Option<String> = Some(Crafting::GOLD.to_string());
        if gem_used {
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some(&format!("what sort of gem do you want to put in the {}?", jstr(&jewelry_shape))),
            )?;
            let gem_multi_selection: i32 = multi_player_strs(cx, player, &options.to_vec()).await?;
            if (gem_multi_selection < 0) || (gem_multi_selection > options.len()) {
                return Ok(None);
            }
            gem = options.get(gem_multi_selection)?;
        }
        return Ok(self.get_crafting_def_by_shape_and_gem(cx, player, jewelry_shape.clone(), gem.clone())?);
    }
    pub fn get_crafting_def_by_shape_and_gem(
        &self,
        cx: &Cx,
        player: Player,
        shape: Option<String>,
        gem: Option<String>,
    ) -> Result<Option<ItemCraftingDef>> {
        let mut crafting_product_item_id: i32 = -1;
        'sw2: {
            match nn(&shape)?.as_str() {
                Crafting::RING => {
                    match nn(&gem)?.as_str() {
                        Crafting::GOLD => {
                            crafting_product_item_id = ItemId::GOLD_RING.id();
                        }
                        Crafting::SAPPHIRE => {
                            crafting_product_item_id = ItemId::SAPPHIRE_RING.id();
                        }
                        Crafting::EMERALD => {
                            crafting_product_item_id = ItemId::EMERALD_RING.id();
                        }
                        Crafting::RUBY => {
                            crafting_product_item_id = ItemId::RUBY_RING.id();
                        }
                        Crafting::DIAMOND => {
                            crafting_product_item_id = ItemId::DIAMOND_RING.id();
                        }
                        Crafting::DRAGONSTONE | Crafting::DRAGONSTONE_2 => {
                            crafting_product_item_id = ItemId::DRAGONSTONE_RING.id();
                        }
                        Crafting::OPAL => {
                            crafting_product_item_id = ItemId::OPAL_RING.id();
                        }
                        _ => {}
                    }
                    break 'sw2;
                }
                Crafting::NECKLACE => {
                    match nn(&gem)?.as_str() {
                        Crafting::GOLD => {
                            crafting_product_item_id = ItemId::GOLD_NECKLACE.id();
                        }
                        Crafting::SAPPHIRE => {
                            crafting_product_item_id = ItemId::SAPPHIRE_NECKLACE.id();
                        }
                        Crafting::EMERALD => {
                            crafting_product_item_id = ItemId::EMERALD_NECKLACE.id();
                        }
                        Crafting::RUBY => {
                            crafting_product_item_id = ItemId::RUBY_NECKLACE.id();
                        }
                        Crafting::DIAMOND => {
                            crafting_product_item_id = ItemId::DIAMOND_NECKLACE.id();
                        }
                        Crafting::DRAGONSTONE | Crafting::DRAGONSTONE_2 => {
                            crafting_product_item_id = ItemId::DRAGONSTONE_NECKLACE.id();
                        }
                        _ => {}
                    }
                    break 'sw2;
                }
                Crafting::AMULET => {
                    match nn(&gem)?.as_str() {
                        Crafting::GOLD => {
                            crafting_product_item_id = ItemId::UNSTRUNG_GOLD_AMULET.id();
                        }
                        Crafting::SAPPHIRE => {
                            crafting_product_item_id = ItemId::UNSTRUNG_SAPPHIRE_AMULET.id();
                        }
                        Crafting::EMERALD => {
                            crafting_product_item_id = ItemId::UNSTRUNG_EMERALD_AMULET.id();
                        }
                        Crafting::RUBY => {
                            crafting_product_item_id = ItemId::UNSTRUNG_RUBY_AMULET.id();
                        }
                        Crafting::DIAMOND => {
                            crafting_product_item_id = ItemId::UNSTRUNG_DIAMOND_AMULET.id();
                        }
                        Crafting::DRAGONSTONE | Crafting::DRAGONSTONE_2 => {
                            crafting_product_item_id = ItemId::UNSTRUNG_DRAGONSTONE_AMULET.id();
                        }
                        _ => {}
                    }
                    break 'sw2;
                }
                Crafting::CROWN => {
                    match nn(&gem)?.as_str() {
                        Crafting::GOLD => {
                            crafting_product_item_id = ItemId::GOLD_CROWN.id();
                        }
                        Crafting::SAPPHIRE => {
                            crafting_product_item_id = ItemId::SAPPHIRE_CROWN.id();
                        }
                        Crafting::EMERALD => {
                            crafting_product_item_id = ItemId::EMERALD_CROWN.id();
                        }
                        Crafting::RUBY => {
                            crafting_product_item_id = ItemId::RUBY_CROWN.id();
                        }
                        Crafting::DIAMOND => {
                            crafting_product_item_id = ItemId::DIAMOND_CROWN.id();
                        }
                        Crafting::DRAGONSTONE | Crafting::DRAGONSTONE_2 => {
                            crafting_product_item_id = ItemId::DRAGONSTONE_CROWN.id();
                        }
                        _ => {}
                    }
                    break 'sw2;
                }
                _ => {
                    return Ok(None);
                }
            }
        }
        return Ok(player
            .get_world(cx)?
            .get_server(cx)?
            .get_entity_handler(cx)?
            .get_crafting_def(cx, crafting_product_item_id)?);
    }
    pub fn has_required_mould(&self, cx: &Cx, player: Player, jewelry_shape: Option<String>) -> Result<bool> {
        if player.get_carried_items(cx)?.get_inventory(cx)?.count_id(
            cx,
            nn(&cx.statics::<CraftingStatics>()?.gold_moulds.get().get(&nn(&jewelry_shape)?))?.item_id.get(),
            Some(false),
        )? < 1
        {
            player.player_server_message(
                cx,
                MessageType::QUEST,
                nn(&cx.statics::<CraftingStatics>()?.gold_moulds.get().get(&nn(&jewelry_shape)?))?
                    .fail_string
                    .get()
                    .as_deref(),
            )?;
            return Ok(false);
        }
        return Ok(true);
    }
    pub async fn batch_gold_jewelry(
        &self,
        cx: &Cx,
        player: Player,
        item: Item,
        def: Option<ItemCraftingDef>,
    ) -> Result<()> {
        if !can_receive(cx, player, Item::new(cx, nn(&def)?.get_item_id(cx)?)?)? {
            player.message(cx, Some("Your client does not support the desired object"))?;
            return Ok(());
        }
        if player.get_skills(cx)?.get_level(cx, skill::crafting(cx)?.id(cx)?)? < nn(&def)?.get_req_level(cx)? {
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some(&format!("You need a crafting skill of level {} to make this", nn(&def)?.get_req_level(cx)?)),
            )?;
            return Ok(());
        }
        if self.check_fatigue(cx, player)? {
            return Ok(());
        }
        // Get last gold bar in inventory.
        let gold_bar: Option<Item> = player.get_carried_items(cx)?.get_inventory(cx)?.get(
            cx,
            player.get_carried_items(cx)?.get_inventory(cx)?.get_last_index_by_id(
                cx,
                item.get_catalog_id(cx)?,
                Some(false),
            )?,
        )?;
        if gold_bar.is_none() {
            // this message is inauthentic; authentically can't happen b/c there's no batching
            player.message(cx, Some("You don't have a gold bar."))?;
            return Ok(());
        }
        let mut result: Item;
        if (nn(&gold_bar)?.get_catalog_id(cx)? == ItemId::GOLD_BAR_FAMILYCREST.id())
            && (nn(&def)?.get_item_id(cx)? == ItemId::RUBY_RING.id())
        {
            result = Item::new_i32_i32(cx, ItemId::RUBY_RING_FAMILYCREST.id(), 1)?;
        } else if (nn(&gold_bar)?.get_catalog_id(cx)? == ItemId::GOLD_BAR_FAMILYCREST.id())
            && (nn(&def)?.get_item_id(cx)? == ItemId::RUBY_NECKLACE.id())
        {
            result = Item::new_i32_i32(cx, ItemId::RUBY_NECKLACE_FAMILYCREST.id(), 1)?;
        } else {
            result = Item::new_i32_i32(cx, nn(&def)?.get_item_id(cx)?, 1)?;
        }
        // Get last gem in inventory.
        let mut gem_item: Option<Item> = None;
        if nn(&def)?.get_req_gem(cx)? != ItemId::NOTHING.id() {
            gem_item = player.get_carried_items(cx)?.get_inventory(cx)?.get(
                cx,
                player.get_carried_items(cx)?.get_inventory(cx)?.get_last_index_by_id(
                    cx,
                    nn(&def)?.get_req_gem(cx)?,
                    Some(false),
                )?,
            )?;
            if gem_item.is_none() {
                self.tell_player_no_gem(cx, player, def)?;
                return Ok(());
            }
        }
        // Remove items
        delay_none(cx).await?;
        self.tell_player_successfully_produced_crafting_product(cx, player, def)?;
        // The gold bar or the gem may be gone by the end of the wait, a deliberate deviation (design §2, U179).
        if (nn(&def)?.get_req_gem(cx)? != ItemId::NOTHING.id()) && (!ifheld(cx, player, nn(&def)?.get_req_gem(cx)?, 1)?)
        {
            return Ok(());
        }
        if player.get_carried_items(cx)?.remove(cx, gold_bar)? == ((-1) as i64) {
            return Ok(());
        }
        if nn(&def)?.get_req_gem(cx)? != ItemId::NOTHING.id() {
            let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, nn(&def)?.get_req_gem(cx)?)?))?;
        }
        let _ = player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(result))?;
        player.inc_exp(cx, skill::crafting(cx)?.id(cx)?, nn(&def)?.get_exp(cx)?, true)?;
        // Repeat
        updatebatch(cx)?;
        if (!ifinterrupted(cx)?) && (!isbatchcomplete(cx)?) {
            delay_none(cx).await?;
            Box::pin(self.batch_gold_jewelry(cx, player, item, def)).await?;
        }
        Ok(())
    }
    pub fn tell_player_successfully_produced_crafting_product(
        &self,
        cx: &Cx,
        player: Player,
        def: Option<ItemCraftingDef>,
    ) -> Result<()> {
        match ItemId::get_by_id(cx, nn(&def)?.get_item_id(cx)?)? {
            ItemId::GOLD_RING => {
                player.player_server_message(cx, MessageType::QUEST, Some("You make a gold ring"))?;
                return Ok(());
            }
            ItemId::GOLD_NECKLACE => {
                player.player_server_message(cx, MessageType::QUEST, Some("You make a gold necklace"))?;
                return Ok(());
            }
            ItemId::UNSTRUNG_GOLD_AMULET => {
                player.player_server_message(cx, MessageType::QUEST, Some("You make a gold amulet"))?;
                return Ok(());
            }
            ItemId::GOLD_CROWN => {
                player.player_server_message(cx, MessageType::QUEST, Some("You make a gold crown"))?;
                return Ok(());
            }
            ItemId::SAPPHIRE_RING => {
                player.player_server_message(cx, MessageType::QUEST, Some("You make a Sapphire ring"))?;
                return Ok(());
            }
            ItemId::SAPPHIRE_NECKLACE => {
                player.player_server_message(cx, MessageType::QUEST, Some("You make a Sapphire necklace"))?;
                return Ok(());
            }
            ItemId::UNSTRUNG_SAPPHIRE_AMULET => {
                player.player_server_message(cx, MessageType::QUEST, Some("You make a Sapphire amulet"))?;
                return Ok(());
            }
            ItemId::SAPPHIRE_CROWN => {
                player.player_server_message(cx, MessageType::QUEST, Some("You make a Sapphire crown"))?;
                return Ok(());
            }
            ItemId::EMERALD_RING => {
                player.player_server_message(cx, MessageType::QUEST, Some("You make an Emerald ring"))?;
                return Ok(());
            }
            ItemId::EMERALD_NECKLACE => {
                player.player_server_message(cx, MessageType::QUEST, Some("You make an Emerald necklace"))?;
                return Ok(());
            }
            ItemId::UNSTRUNG_EMERALD_AMULET => {
                player.player_server_message(cx, MessageType::QUEST, Some("You make an Emerald amulet"))?;
                return Ok(());
            }
            ItemId::EMERALD_CROWN => {
                player.player_server_message(cx, MessageType::QUEST, Some("You make an Emerald crown"))?;
                return Ok(());
            }
            ItemId::RUBY_RING => {
                player.player_server_message(cx, MessageType::QUEST, Some("You make a ruby ring"))?;
                return Ok(());
            }
            ItemId::RUBY_NECKLACE => {
                player.player_server_message(cx, MessageType::QUEST, Some("You make a ruby necklace"))?;
                return Ok(());
            }
            ItemId::UNSTRUNG_RUBY_AMULET => {
                player.player_server_message(cx, MessageType::QUEST, Some("You make a ruby amulet"))?;
                return Ok(());
            }
            ItemId::RUBY_CROWN => {
                player.player_server_message(cx, MessageType::QUEST, Some("You make a ruby crown"))?;
                return Ok(());
            }
            ItemId::DIAMOND_RING => {
                player.player_server_message(cx, MessageType::QUEST, Some("You make a diamond ring"))?;
                return Ok(());
            }
            ItemId::DIAMOND_NECKLACE => {
                player.player_server_message(cx, MessageType::QUEST, Some("You make a diamond necklace"))?;
                return Ok(());
            }
            ItemId::UNSTRUNG_DIAMOND_AMULET => {
                player.player_server_message(cx, MessageType::QUEST, Some("You make a diamond amulet"))?;
                return Ok(());
            }
            ItemId::DIAMOND_CROWN => {
                player.player_server_message(cx, MessageType::QUEST, Some("You make a diamond crown"))?;
                return Ok(());
            }
            ItemId::DRAGONSTONE_RING => {
                player.player_server_message(cx, MessageType::QUEST, Some("You make a dragonstone ring"))?;
                return Ok(());
            }
            ItemId::DRAGONSTONE_NECKLACE => {
                player.player_server_message(cx, MessageType::QUEST, Some("You make a dragonstone necklace"))?;
                return Ok(());
            }
            ItemId::UNSTRUNG_DRAGONSTONE_AMULET => {
                player.player_server_message(cx, MessageType::QUEST, Some("You make a dragonstone amulet"))?;
                return Ok(());
            }
            ItemId::DRAGONSTONE_CROWN => {
                player.player_server_message(cx, MessageType::QUEST, Some("You make a dragonstone crown"))?;
                return Ok(());
            }
            ItemId::OPAL_RING => {
                player.player_server_message(cx, MessageType::QUEST, Some("You make an opal ring"))?;
                return Ok(());
            }
            _ => {
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some("Programmer has not defined a message for successfully crafting this product."),
                )?;
                player.player_server_message(cx, MessageType::QUEST, Some("Please report this."))?;
            }
        }
        Ok(())
    }
    pub fn tell_player_no_gem(&self, cx: &Cx, player: Player, def: Option<ItemCraftingDef>) -> Result<()> {
        match ItemId::get_by_id(cx, nn(&def)?.get_item_id(cx)?)? {
            ItemId::SAPPHIRE_RING => {
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some("You do not have a cut sapphire to make a sapphire ring"),
                )?;
                return Ok(());
            }
            ItemId::SAPPHIRE_NECKLACE => {
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some("You do not have a cut sapphire to make a sapphire necklace"),
                )?;
                return Ok(());
            }
            ItemId::UNSTRUNG_SAPPHIRE_AMULET => {
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some("You do not have a cut sapphire to make a sapphire amulet"),
                )?;
                return Ok(());
            }
            ItemId::SAPPHIRE_CROWN => {
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some("You do not have a cut sapphire to make a sapphire crown"),
                )?;
                return Ok(());
            }
            ItemId::EMERALD_RING => {
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some("You do not have a cut Emerald to make a Emerald ring"),
                )?;
                return Ok(());
            }
            ItemId::EMERALD_NECKLACE => {
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some("You do not have a cut Emerald to make a Emerald necklace"),
                )?;
                return Ok(());
            }
            ItemId::UNSTRUNG_EMERALD_AMULET => {
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some("You do not have a cut Emerald to make a Emerald amulet"),
                )?;
                return Ok(());
            }
            ItemId::EMERALD_CROWN => {
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some("You do not have a cut Emerald to make a Emerald crown"),
                )?;
                return Ok(());
            }
            ItemId::RUBY_RING => {
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some("You do not have a cut ruby to make a ruby ring"),
                )?;
                return Ok(());
            }
            ItemId::RUBY_NECKLACE => {
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some("You do not have a cut ruby to make a ruby necklace"),
                )?;
                return Ok(());
            }
            ItemId::UNSTRUNG_RUBY_AMULET => {
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some("You do not have a cut ruby to make a ruby amulet"),
                )?;
                return Ok(());
            }
            ItemId::RUBY_CROWN => {
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some("You do not have a cut ruby to make a ruby crown"),
                )?;
                return Ok(());
            }
            ItemId::DIAMOND_RING => {
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some("You do not have a cut diamond to make a diamond ring"),
                )?;
                return Ok(());
            }
            ItemId::DIAMOND_NECKLACE => {
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some("You do not have a cut diamond to make a diamond necklace"),
                )?;
                return Ok(());
            }
            ItemId::UNSTRUNG_DIAMOND_AMULET => {
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some("You do not have a cut diamond to make a diamond amulet"),
                )?;
                return Ok(());
            }
            ItemId::DIAMOND_CROWN => {
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some("You do not have a cut diamond to make a diamond crown"),
                )?;
                return Ok(());
            }
            ItemId::DRAGONSTONE_RING => {
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some("You do not have a cut dragonstone to make a dragonstone ring"),
                )?;
                return Ok(());
            }
            ItemId::DRAGONSTONE_NECKLACE => {
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some("You do not have a cut dragonstone to make a dragonstone necklace"),
                )?;
                return Ok(());
            }
            ItemId::UNSTRUNG_DRAGONSTONE_AMULET => {
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some("You do not have a dragonstone to make a dragonstone amulet"),
                )?;
                return Ok(());
            }
            ItemId::DRAGONSTONE_CROWN => {
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some("You do not have a cut dragonstone to make a dragonstone crown"),
                )?;
                return Ok(());
            }
            ItemId::OPAL_RING => {
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some("You do not have a cut opal to make an opal ring"),
                )?;
                return Ok(());
            }
            _ => {
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some("Programmer has not defined a message for failing to have the required gem."),
                )?;
                player.player_server_message(cx, MessageType::QUEST, Some("Please report this."))?;
                return Ok(());
            }
        }
        Ok(())
    }
    pub async fn do_silver_jewelry(&self, cx: &Cx, item: Item, player: Player) -> Result<()> {
        let reply: AtomicReference = AtomicReference::new(cx)?;
        // select type
        let options: List<String> = List::new();
        options.add_all(&list!["Holy Symbol of Saradomin".to_string(),]);
        let max_item_id: i32 = player.get_config(cx)?.restrict_item_id(cx)?;
        let jewelry_id: i32 = ItemId::UNSTRUNG_UNHOLY_SYMBOL_OF_ZAMORAK.id();
        if math_util::max_unsigned(cx, max_item_id, jewelry_id)? == max_item_id {
            options.add("Unholy symbol of Zamorak".to_string());
        }
        let final_options: Arr<Option<String>> = Arr::filled(options.size(), None)?;
        let type_: i32 = multi_player_strs(cx, player, &options.to_array_into(&final_options).to_vec()).await?;
        if (type_ < 0) || (type_ > final_options.len()) {
            return Ok(());
        }
        reply.set(cx, final_options.get(type_)?)?;
        let results: Arr<i32> =
            arr![ItemId::UNSTRUNG_HOLY_SYMBOL_OF_SARADOMIN.id(), ItemId::UNSTRUNG_UNHOLY_SYMBOL_OF_ZAMORAK.id(),];
        if player.get_carried_items(cx)?.get_inventory(cx)?.count_id(
            cx,
            Arr::of(Crafting::SILVER_MOULDS).get(type_)?,
            Some(false),
        )? <= 0
        {
            player.message(
                cx,
                Some(&format!(
                    "You need a {} to make a {}!",
                    nn(&player
                        .get_world(cx)?
                        .get_server(cx)?
                        .get_entity_handler(cx)?
                        .get_item_def(cx, Arr::of(Crafting::SILVER_MOULDS).get(type_)?)?)?
                    .get_name(cx)?,
                    jstr(&reply.get::<String>(cx)?)
                )),
            )?;
            return Ok(());
        }
        let mut repeat: i32 = 1;
        if nn(&config(cx)?)?.batch_progression(cx)? {
            repeat =
                player.get_carried_items(cx)?.get_inventory(cx)?.count_id(cx, item.get_catalog_id(cx)?, Some(false))?;
        }
        startbatch(cx, repeat)?;
        self.batch_silver_jewelry(cx, player, item, results.clone(), type_, reply).await?;
        Ok(())
    }
    pub async fn batch_silver_jewelry(
        &self,
        cx: &Cx,
        player: Player,
        item: Item,
        results: Arr<i32>,
        type_: i32,
        reply: AtomicReference,
    ) -> Result<()> {
        let result: Item = Item::new(cx, results.get(type_)?)?;
        if !can_receive(cx, player, result)? {
            player.message(cx, Some("Your client does not support the desired object"))?;
            return Ok(());
        }
        if player.get_skills(cx)?.get_level(cx, skill::crafting(cx)?.id(cx)?)? < 16 {
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some("You need a crafting skill of level 16 to make this"),
            )?;
            return Ok(());
        }
        if self.check_fatigue(cx, player)? {
            return Ok(());
        }
        let silver_mould: Option<Item> = player.get_carried_items(cx)?.get_inventory(cx)?.get(
            cx,
            player.get_carried_items(cx)?.get_inventory(cx)?.get_last_index_by_id(
                cx,
                Arr::of(Crafting::SILVER_MOULDS).get(type_)?,
                Some(false),
            )?,
        )?;
        if silver_mould.is_none() {
            player.message(
                cx,
                Some(&format!(
                    "You need a {} to make a {}!",
                    nn(&player
                        .get_world(cx)?
                        .get_server(cx)?
                        .get_entity_handler(cx)?
                        .get_item_def(cx, Arr::of(Crafting::SILVER_MOULDS).get(type_)?)?)?
                    .get_name(cx)?,
                    jstr(&reply.get::<String>(cx)?)
                )),
            )?;
            return Ok(());
        }
        let silver: Option<Item> = player.get_carried_items(cx)?.get_inventory(cx)?.get(
            cx,
            player.get_carried_items(cx)?.get_inventory(cx)?.get_last_index_by_id(
                cx,
                item.get_catalog_id(cx)?,
                Some(false),
            )?,
        )?;
        if silver.is_none() {
            return Ok(());
        }
        thinkbubble(cx, silver)?;
        let _ = player.get_carried_items(cx)?.remove(cx, silver)?;
        delay(cx, 2).await?;
        player.player_server_message(
            cx,
            MessageType::QUEST,
            Some(&format!("You make a {}", nn(&result.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?)),
        )?;
        let _ = player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(result))?;
        player.inc_exp(cx, skill::crafting(cx)?.id(cx)?, 200, true)?;
        // Repeat
        updatebatch(cx)?;
        if (!ifinterrupted(cx)?) && (!isbatchcomplete(cx)?) {
            delay_none(cx).await?;
            Box::pin(self.batch_silver_jewelry(cx, player, item, results.clone(), type_, reply)).await?;
        }
        Ok(())
    }
    pub async fn do_pottery_molding(&self, cx: &Cx, item: Item, player: Player) -> Result<()> {
        let options: List<String> = List::new();
        options.add_all(&list!["Pie dish".to_string(), "Pot".to_string(),]);
        let max_item_id: i32 = player.get_config(cx)?.restrict_item_id(cx)?;
        let bowl_id: i32 = ItemId::UNFIRED_BOWL.id();
        if math_util::max_unsigned(cx, max_item_id, bowl_id)? == max_item_id {
            options.add("Bowl".to_string());
        }
        let final_options: Arr<Option<String>> = Arr::filled(options.size(), None)?;
        let type_: i32 = multi_player_strs(cx, player, &options.to_array_into(&final_options).to_vec()).await?;
        if (type_ < 0) || (type_ > final_options.len()) {
            return Ok(());
        }
        let mut req_lvl: i32 = 0;
        let mut exp: i32 = 0;
        let mut result: Item;
        let msg: AtomicReference = AtomicReference::new(cx)?;
        match type_ {
            1 => {
                result = Item::new_i32_i32(cx, ItemId::UNFIRED_POT.id(), 1)?;
                req_lvl = 1;
                exp = 25;
                // should not use this, as pot is made at level 1
                msg.set(cx, Some("a pot".to_string()))?;
            }
            0 => {
                result = Item::new_i32_i32(cx, ItemId::UNFIRED_PIE_DISH.id(), 1)?;
                req_lvl = if !nn(&config(cx)?)?.old_skill_defs(cx)? { 4 } else { 3 };
                exp = if !nn(&config(cx)?)?.old_skill_defs(cx)? { 60 } else { 30 };
                msg.set(cx, Some("pie dishes".to_string()))?;
            }
            2 => {
                result = Item::new_i32_i32(cx, ItemId::UNFIRED_BOWL.id(), 1)?;
                req_lvl = if !nn(&config(cx)?)?.old_skill_defs(cx)? { 7 } else { 5 };
                exp = if !nn(&config(cx)?)?.old_skill_defs(cx)? { 40 } else { 30 };
                msg.set(cx, Some("a bowl".to_string()))?;
            }
            _ => {
                player.message(cx, Some("Nothing interesting happens"))?;
                return Ok(());
            }
        }
        let mut repeat: i32 = 1;
        if nn(&config(cx)?)?.batch_progression(cx)? {
            repeat =
                player.get_carried_items(cx)?.get_inventory(cx)?.count_id(cx, item.get_catalog_id(cx)?, Some(false))?;
        }
        startbatch(cx, repeat)?;
        self.batch_pottery_moulding(cx, player, item, req_lvl, result, msg, exp).await?;
        Ok(())
    }
    pub async fn batch_pottery_moulding(
        &self,
        cx: &Cx,
        player: Player,
        item: Item,
        req_lvl: i32,
        result: Item,
        msg: AtomicReference,
        exp: i32,
    ) -> Result<()> {
        if !can_receive(cx, player, result)? {
            player.message(cx, Some("Your client does not support the desired object"))?;
            return Ok(());
        }
        if player.get_skills(cx)?.get_level(cx, skill::crafting(cx)?.id(cx)?)? < req_lvl {
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some(&format!(
                    "You need to have a crafting of level {} or higher to make {}",
                    req_lvl,
                    jstr(&msg.get::<String>(cx)?)
                )),
            )?;
            return Ok(());
        }
        if self.check_fatigue(cx, player)? {
            return Ok(());
        }
        let soft_clay: Option<Item> = player.get_carried_items(cx)?.get_inventory(cx)?.get(
            cx,
            player.get_carried_items(cx)?.get_inventory(cx)?.get_last_index_by_id(
                cx,
                item.get_catalog_id(cx)?,
                Some(false),
            )?,
        )?;
        if soft_clay.is_none() {
            return Ok(());
        }
        delay_none(cx).await?;
        // The clay may be gone by the end of the wait, a deliberate deviation (design §2, U179).
        if player.get_carried_items(cx)?.remove(cx, soft_clay)? == ((-1) as i64) {
            return Ok(());
        }
        thinkbubble(cx, soft_clay)?;
        player.player_server_message(
            cx,
            MessageType::QUEST,
            Some(&format!(
                "you make the clay into a {}",
                self.pottery_item_name(cx, nn(&result.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?)?
            )),
        )?;
        let _ = player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(result))?;
        player.inc_exp(cx, skill::crafting(cx)?.id(cx)?, exp, true)?;
        // Repeat
        updatebatch(cx)?;
        if (!ifinterrupted(cx)?) && (!isbatchcomplete(cx)?) {
            delay_none(cx).await?;
            Box::pin(self.batch_pottery_moulding(cx, player, item, req_lvl, result, msg, exp)).await?;
        }
        Ok(())
    }
    pub async fn do_pottery_firing(&self, cx: &Cx, item: Item, player: Player) -> Result<()> {
        let mut req_lvl: i32 = 0;
        let mut xp: i32 = 0;
        let mut result: Item;
        let msg: AtomicReference = AtomicReference::new(cx)?;
        match ItemId::get_by_id(cx, item.get_catalog_id(cx)?)? {
            ItemId::UNFIRED_POT => {
                result = Item::new_i32_i32(cx, ItemId::POT.id(), 1)?;
                req_lvl = 1;
                xp = if !nn(&config(cx)?)?.old_skill_defs(cx)? { 25 } else { 0 };
                // should not use this, as pot is made at level 1
                msg.set(cx, Some("a pot".to_string()))?;
            }
            ItemId::UNFIRED_PIE_DISH => {
                result = Item::new_i32_i32(cx, ItemId::PIE_DISH.id(), 1)?;
                req_lvl = if !nn(&config(cx)?)?.old_skill_defs(cx)? { 4 } else { 3 };
                xp = if !nn(&config(cx)?)?.old_skill_defs(cx)? { 40 } else { 30 };
                msg.set(cx, Some("pie dishes".to_string()))?;
            }
            ItemId::UNFIRED_BOWL => {
                result = Item::new_i32_i32(cx, ItemId::BOWL.id(), 1)?;
                req_lvl = if !nn(&config(cx)?)?.old_skill_defs(cx)? { 7 } else { 5 };
                xp = if !nn(&config(cx)?)?.old_skill_defs(cx)? { 60 } else { 30 };
                msg.set(cx, Some("a bowl".to_string()))?;
            }
            _ => {
                player.message(cx, Some("Nothing interesting happens"))?;
                return Ok(());
            }
        }
        let exp: i32 = xp;
        let mut repeat: i32 = 1;
        if nn(&config(cx)?)?.batch_progression(cx)? {
            repeat =
                player.get_carried_items(cx)?.get_inventory(cx)?.count_id(cx, item.get_catalog_id(cx)?, Some(false))?;
        }
        startbatch(cx, repeat)?;
        self.batch_pottery_firing(cx, player, item, req_lvl, result, msg, exp).await?;
        Ok(())
    }
    pub async fn batch_pottery_firing(
        &self,
        cx: &Cx,
        player: Player,
        item: Item,
        req_lvl: i32,
        result: Item,
        msg: AtomicReference,
        exp: i32,
    ) -> Result<()> {
        if !can_receive(cx, player, result)? {
            player.message(cx, Some("Your client does not support the desired object"))?;
            return Ok(());
        }
        if player.get_skills(cx)?.get_level(cx, skill::crafting(cx)?.id(cx)?)? < req_lvl {
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some(&format!(
                    "You need to have a crafting of level {} or higher to make {}",
                    req_lvl,
                    jstr(&msg.get::<String>(cx)?)
                )),
            )?;
            return Ok(());
        }
        if self.check_fatigue(cx, player)? {
            return Ok(());
        }
        let unfired_clay: Option<Item> = player.get_carried_items(cx)?.get_inventory(cx)?.get(
            cx,
            player.get_carried_items(cx)?.get_inventory(cx)?.get_last_index_by_id(
                cx,
                item.get_catalog_id(cx)?,
                Some(false),
            )?,
        )?;
        if unfired_clay.is_none() {
            return Ok(());
        }
        thinkbubble(cx, unfired_clay)?;
        let pottery_item: String =
            self.pottery_item_name(cx, nn(&item.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?)?;
        player.player_server_message(
            cx,
            MessageType::QUEST,
            Some(&format!("You put the {} in the oven", pottery_item)),
        )?;
        let _ = player.get_carried_items(cx)?.remove(cx, unfired_clay)?;
        delay(cx, 3).await?;
        if formulae::crack_pot(cx, req_lvl, player.get_skills(cx)?.get_level(cx, skill::crafting(cx)?.id(cx)?)?)? {
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some(&format!("The {} cracks in the oven, you throw it away.", pottery_item)),
            )?;
        // TODO: Check if is authentic message
        } else {
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some(&format!("the {} hardens in the oven", pottery_item)),
            )?;
            delay(cx, 3).await?;
            let mut finished_pottery_item: String =
                fastrsc_java::string::to_lower_case(&nn(&result.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?);
            // Remap pie dish -> dish
            if finished_pottery_item == "pie dish" {
                finished_pottery_item = "dish".to_string();
            }
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some(&format!("You remove a {} from the oven", finished_pottery_item)),
            )?;
            let _ = player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(result))?;
            player.inc_exp(cx, skill::crafting(cx)?.id(cx)?, exp, true)?;
        }
        // Repeat
        updatebatch(cx)?;
        if (!ifinterrupted(cx)?) && (!isbatchcomplete(cx)?) {
            delay_none(cx).await?;
            Box::pin(self.batch_pottery_firing(cx, player, item, req_lvl, result, msg, exp)).await?;
        }
        Ok(())
    }
    pub async fn do_glass_making(&self, cx: &Cx, item: Item, player: Player) -> Result<()> {
        let other_item: i32 =
            if item.get_catalog_id(cx)? == ItemId::SAND.id() { ItemId::SODA_ASH.id() } else { ItemId::SAND.id() };
        let mut repeat: i32 = 1;
        if nn(&config(cx)?)?.batch_progression(cx)? {
            repeat =
                player.get_carried_items(cx)?.get_inventory(cx)?.count_id(cx, item.get_catalog_id(cx)?, Some(false))?;
            repeat =
                player.get_carried_items(cx)?.get_inventory(cx)?.count_id(cx, other_item, Some(false))?.min(repeat);
        }
        startbatch(cx, repeat)?;
        self.batch_glass_making(cx, player, item, other_item).await?;
        Ok(())
    }
    pub async fn batch_glass_making(&self, cx: &Cx, player: Player, item: Item, other_item: i32) -> Result<()> {
        if !can_receive(cx, player, Item::new(cx, ItemId::MOLTEN_GLASS.id())?)? {
            player.message(cx, Some("Your client does not support the desired object"))?;
            return Ok(());
        }
        if self.check_fatigue(cx, player)? {
            return Ok(());
        }
        let inventory: Inventory = player.get_carried_items(cx)?.get_inventory(cx)?;
        let item1: Option<Item> = inventory.get(cx, inventory.get_last_index_by_id(cx, other_item, Some(false))?)?;
        let item2: Option<Item> =
            inventory.get(cx, inventory.get_last_index_by_id(cx, item.get_catalog_id(cx)?, Some(false))?)?;
        if item1.is_none() || item2.is_none() {
            return Ok(());
        }
        thinkbubble(cx, item2)?;
        player.player_server_message(
            cx,
            MessageType::QUEST,
            Some("you heat the sand and soda ash in the furnace to make glass"),
        )?;
        let _ = player.get_carried_items(cx)?.remove(cx, item1)?;
        let _ = player.get_carried_items(cx)?.remove(cx, item2)?;
        delay_none(cx).await?;
        let _ = inventory.add(cx, Some(Item::new_i32_i32(cx, ItemId::MOLTEN_GLASS.id(), 1)?))?;
        let _ = inventory.add(cx, Some(Item::new_i32_i32(cx, ItemId::BUCKET.id(), 1)?))?;
        player.inc_exp(cx, skill::crafting(cx)?.id(cx)?, 80, true)?;
        // Repeat
        updatebatch(cx)?;
        if (!ifinterrupted(cx)?) && (!isbatchcomplete(cx)?) {
            delay_none(cx).await?;
            Box::pin(self.batch_glass_making(cx, player, item, other_item)).await?;
        }
        Ok(())
    }
    pub async fn do_glass_blowing(&self, cx: &Cx, player: Player, pipe: Item, glass: Item) -> Result<()> {
        if glass.get_catalog_id(cx)? != ItemId::MOLTEN_GLASS.id() {
            return Ok(());
        }
        player.message(cx, Some("what would you like to make?"))?;
        let options: Arr<Option<String>> =
            arr![Some("Vial".to_string()), Some("orb".to_string()), Some("Beer glass".to_string()),];
        let type_: i32 = multi_player_strs(cx, player, &options.to_vec()).await?;
        if (type_ < 0) || (type_ > 2) {
            return Ok(());
        }
        let mut result: Item;
        let mut req_lvl: i32 = 0;
        let mut exp: i32 = 0;
        let mut result_gen: String;
        match type_ {
            0 => {
                result = Item::new_i32_i32(cx, ItemId::EMPTY_VIAL.id(), 1)?;
                req_lvl = 33;
                exp = 140;
                result_gen = "vials".to_string();
            }
            1 => {
                result = Item::new_i32_i32(cx, ItemId::UNPOWERED_ORB.id(), 1)?;
                req_lvl = 46;
                exp = 210;
                result_gen = "orbs".to_string();
            }
            2 => {
                result = Item::new_i32_i32(cx, ItemId::BEER_GLASS.id(), 1)?;
                req_lvl = 1;
                exp = 70;
                // should not use this, as beer glass is made at level 1
                result_gen = "beer glasses".to_string();
            }
            _ => {
                return Ok(());
            }
        }
        let mut repeat: i32 = 1;
        if nn(&config(cx)?)?.batch_progression(cx)? {
            repeat = player.get_carried_items(cx)?.get_inventory(cx)?.count_id(
                cx,
                glass.get_catalog_id(cx)?,
                Some(false),
            )?;
        }
        startbatch(cx, repeat)?;
        self.batch_glass_blowing(cx, player, Some(glass), result, req_lvl, exp, result_gen.clone()).await?;
        Ok(())
    }
    pub async fn batch_glass_blowing(
        &self,
        cx: &Cx,
        player: Player,
        mut glass: Option<Item>,
        result: Item,
        req_lvl: i32,
        exp: i32,
        result_gen: String,
    ) -> Result<()> {
        if !can_receive(cx, player, result)? {
            player.message(cx, Some("Your client does not support the desired object"))?;
            return Ok(());
        }
        let inventory: Inventory = player.get_carried_items(cx)?.get_inventory(cx)?;
        let config: Option<ServerConfiguration> = functions::config(cx)?;
        if player.get_skills(cx)?.get_level(cx, skill::crafting(cx)?.id(cx)?)? < req_lvl {
            player.message(cx, Some(&format!("You need a crafting level of {} to make {}", req_lvl, result_gen)))?;
            return Ok(());
        }
        if self.check_fatigue(cx, player)? {
            return Ok(());
        }
        glass = player.get_carried_items(cx)?.get_inventory(cx)?.get(
            cx,
            player.get_carried_items(cx)?.get_inventory(cx)?.get_last_index_by_id(
                cx,
                nn(&glass)?.get_catalog_id(cx)?,
                Some(false),
            )?,
        )?;
        if glass.is_none() {
            return Ok(());
        }
        let _ = player.get_carried_items(cx)?.remove(cx, glass)?;
        delay_none(cx).await?;
        let mut message: String =
            format!("You make a {}", nn(&result.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?);
        // Special handling for vials
        let mut amount: i32 = 1;
        if result.get_catalog_id(cx)? == ItemId::EMPTY_VIAL.id() {
            if nn(&config)?.want_custom_quests(cx)? {
                let break_chance: f64 =
                    91.66667 - ((get_current_level(cx, Some(player), skill::crafting(cx)?.id(cx)?)? as f64) / 1.32);
                for loop_ in 0..5 {
                    let hit: f64 = data_conversions::random_double(cx)? * 99.0;
                    if hit > break_chance {
                        amount += 1;
                    }
                }
                message =
                    format!("You make {} vial{}", amount, (if amount != 1 { "s".to_string() } else { "".to_string() }));
                if nn(&player.get_location(cx)?)?.in_bounds(cx, 418, 559, 421, 563)? {
                    result.get_item_status(cx)?.set_noted(cx, true)?;
                }
            }
        }
        player.player_server_message(cx, MessageType::QUEST, Some(&message))?;
        if result.get_noted(cx)? {
            result.get_item_status(cx)?.set_amount(cx, amount)?;
            let _ = inventory.add(cx, Some(result))?;
        } else {
            {
                let mut i: i32 = 0;
                while i < amount {
                    let _ = inventory.add(cx, Some(result))?;
                    i += 1;
                }
            }
        }
        player.inc_exp(cx, skill::crafting(cx)?.id(cx)?, exp, true)?;
        // Repeat
        updatebatch(cx)?;
        if (!ifinterrupted(cx)?) && (!isbatchcomplete(cx)?) {
            delay(cx, 2).await?;
            Box::pin(self.batch_glass_blowing(cx, player, glass, result, req_lvl, exp, result_gen.clone())).await?;
        }
        Ok(())
    }
    pub async fn do_cut_gem(&self, cx: &Cx, player: Player, chisel: Item, gem: Item) -> Result<()> {
        let gem_def: Option<ItemGemDef> = player
            .get_world(cx)?
            .get_server(cx)?
            .get_entity_handler(cx)?
            .get_item_gem_def(cx, gem.get_catalog_id(cx)?)?;
        if gem_def.is_none() {
            if gem.get_catalog_id(cx)? == ItemId::KING_BLACK_DRAGON_SCALE.id() {
                if get_current_level(cx, Some(player), skill::crafting(cx)?.id(cx)?)? < 90 {
                    player.message(cx, Some("You need 90 crafting to split the scales"))?;
                    return Ok(());
                }
                if player
                    .get_carried_items(cx)?
                    .remove(cx, Some(Item::new_i32_i32(cx, ItemId::KING_BLACK_DRAGON_SCALE.id(), 1)?))?
                    > ((-1) as i64)
                {
                    player.message(cx, Some("You chip the massive scale into 5 pieces"))?;
                    give(cx, Some(player), ItemId::CHIPPED_DRAGON_SCALE.id(), 5)?;
                    player.inc_exp(cx, skill::crafting(cx)?.id(cx)?, nn(&config(cx)?)?.game_tick(cx)? * 2, true)?;
                }
            } else {
                player.message(cx, Some("Nothing interesting happens"))?;
            }
            return Ok(());
        }
        let mut repeat: i32 = 1;
        if nn(&config(cx)?)?.batch_progression(cx)? {
            repeat =
                player.get_carried_items(cx)?.get_inventory(cx)?.count_id(cx, gem.get_catalog_id(cx)?, Some(false))?;
        }
        startbatch(cx, repeat)?;
        self.batch_gem_cutting(cx, player, gem, gem_def).await?;
        Ok(())
    }
    pub async fn batch_gem_cutting(
        &self,
        cx: &Cx,
        player: Player,
        gem: Item,
        gem_def: Option<ItemGemDef>,
    ) -> Result<()> {
        if !can_receive(cx, player, Item::new(cx, nn(&gem_def)?.get_gem_id(cx)?)?)? {
            player.message(cx, Some("Your client does not support the desired object"))?;
            return Ok(());
        }
        if player.get_skills(cx)?.get_level(cx, skill::crafting(cx)?.id(cx)?)? < nn(&gem_def)?.get_req_level(cx)? {
            let pluralize: bool = nn(&gem_def)?.get_gem_id(cx)? <= ItemId::UNCUT_DRAGONSTONE.id();
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some(&format!(
                    "you need a crafting level of {} to cut {}",
                    nn(&gem_def)?.get_req_level(cx)?,
                    (if nn(&gem.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?.contains("ruby") {
                        "rubies".to_string()
                    } else {
                        format!(
                            "{}{}",
                            text::replace_first(
                                &nn(&gem.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?,
                                "(?i)uncut ",
                                ""
                            )?,
                            (if pluralize { "s".to_string() } else { "".to_string() })
                        )
                    })
                )),
            )?;
            return Ok(());
        }
        if self.check_fatigue(cx, player)? {
            return Ok(());
        }
        let item: Option<Item> = player.get_carried_items(cx)?.get_inventory(cx)?.get(
            cx,
            player.get_carried_items(cx)?.get_inventory(cx)?.get_last_index_by_id(
                cx,
                gem.get_catalog_id(cx)?,
                Some(false),
            )?,
        )?;
        if item.is_none() {
            return Ok(());
        }
        let _ = player.get_carried_items(cx)?.remove(cx, item)?;
        delay_none(cx).await?;
        let cut_gem: Item = Item::new_i32_i32(cx, nn(&gem_def)?.get_gem_id(cx)?, 1)?;
        // Jade, Opal and red topaz fail handler - 25% chance to fail
        if data_conversions::in_array(cx, Some(self.gems_that_fail.get()), gem.get_catalog_id(cx)?)?
            && formulae::smash_gem(
                cx,
                gem.get_catalog_id(cx)?,
                nn(&gem_def)?.get_req_level(cx)?,
                player.get_skills(cx)?.get_level(cx, skill::crafting(cx)?.id(cx)?)?,
            )?
        {
            player.message(
                cx,
                Some(&format!(
                    "You miss hit the chisel and smash the {} to pieces!",
                    nn(&cut_gem.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?
                )),
            )?;
            let _ = player
                .get_carried_items(cx)?
                .get_inventory(cx)?
                .add(cx, Some(Item::new(cx, ItemId::CRUSHED_GEMSTONE.id())?))?;
            if gem.get_catalog_id(cx)? == ItemId::UNCUT_RED_TOPAZ.id() {
                player.inc_exp(cx, skill::crafting(cx)?.id(cx)?, 25, true)?;
            } else if gem.get_catalog_id(cx)? == ItemId::UNCUT_JADE.id() {
                player.inc_exp(cx, skill::crafting(cx)?.id(cx)?, 20, true)?;
            } else {
                player.inc_exp(cx, skill::crafting(cx)?.id(cx)?, 15, true)?;
            }
        } else {
            let _ = player.get_carried_items(cx)?.get_inventory(cx)?.add_item_bool(cx, Some(cut_gem), true)?;
            let mut gem_name: String = nn(&cut_gem.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?;
            if !data_conversions::in_array(cx, Some(self.gems_that_fail.get()), gem.get_catalog_id(cx)?)? {
                fastrsc_java::string::to_lower_case(&gem_name);
            } else {
                if gem_name == "red topaz" {
                    gem_name = "Red Topaz".to_string();
                } else {
                    gem_name = string_utils::capitalize(cx, &gem_name)?;
                }
            }
            player.message(cx, Some(&format!("You cut the {}", gem_name)))?;
            player.play_sound(cx, "chisel")?;
            player.inc_exp(cx, skill::crafting(cx)?.id(cx)?, nn(&gem_def)?.get_exp(cx)?, true)?;
        }
        updatebatch(cx)?;
        if (!ifinterrupted(cx)?) && (!isbatchcomplete(cx)?) {
            delay(cx, 2).await?;
            Box::pin(self.batch_gem_cutting(cx, player, gem, gem_def)).await?;
        }
        Ok(())
    }
    pub async fn make_leather(&self, cx: &Cx, player: Player, needle: Item, leather: Item) -> Result<()> {
        if leather.get_catalog_id(cx)? != ItemId::LEATHER.id() {
            player.message(cx, Some("Nothing interesting happens"))?;
            return Ok(());
        }
        if player.get_carried_items(cx)?.get_inventory(cx)?.count_id(cx, ItemId::THREAD.id(), Some(false))? < 1 {
            player.message(cx, Some("You need some thread to make anything out of leather"))?;
            return Ok(());
        }
        let custom_leather: bool = nn(&config(cx)?)?.want_custom_leather(cx)?;
        let options: Arr<Option<String>> = if custom_leather {
            arr![
                Some("Armour".to_string()),
                Some("Gloves".to_string()),
                Some("Boots".to_string()),
                Some("More...".to_string()),
                Some("Cancel".to_string()),
            ]
        } else {
            arr![
                Some("Armour".to_string()),
                Some("Gloves".to_string()),
                Some("Boots".to_string()),
                Some("Cancel".to_string()),
            ]
        };
        let type_: i32 = multi_player_strs(cx, player, &options.to_vec()).await?;
        if (type_ < 0) || (type_ > (if custom_leather { 4 } else { 3 })) {
            return Ok(());
        }
        let mut result: Item;
        let mut req_lvl: i32 = 0;
        let mut exp: i32 = 0;
        match type_ {
            0 => {
                result = Item::new_i32_i32(cx, ItemId::LEATHER_ARMOUR.id(), 1)?;
                req_lvl = if !nn(&config(cx)?)?.old_skill_defs(cx)? { 14 } else { 7 };
                exp = 100;
            }
            1 => {
                result = Item::new_i32_i32(cx, ItemId::LEATHER_GLOVES.id(), 1)?;
                req_lvl = 1;
                exp = 55;
            }
            2 => {
                result = Item::new_i32_i32(cx, ItemId::BOOTS.id(), 1)?;
                req_lvl = if !nn(&config(cx)?)?.old_skill_defs(cx)? { 7 } else { 2 };
                exp = 65;
            }
            3 => {
                if !custom_leather {
                    return Ok(());
                }
                let custom_menu: Arr<Option<String>> = arr![
                    Some("Chaps".to_string()),
                    Some("Top".to_string()),
                    Some("Skirt".to_string()),
                    Some("Cancel".to_string()),
                ];
                let custom_type: i32 = multi_player_strs(cx, player, &custom_menu.to_vec()).await?;
                if (custom_type < 0) || (custom_type > 3) {
                    return Ok(());
                }
                match custom_type {
                    0 => {
                        result = Item::new_i32_i32(cx, ItemId::LEATHER_CHAPS.id(), 1)?;
                        req_lvl = if !nn(&config(cx)?)?.old_skill_defs(cx)? { 10 } else { 5 };
                        exp = 80;
                    }
                    1 => {
                        result = Item::new_i32_i32(cx, ItemId::LEATHER_TOP.id(), 1)?;
                        req_lvl = if !nn(&config(cx)?)?.old_skill_defs(cx)? { 14 } else { 7 };
                        exp = 100;
                    }
                    2 => {
                        result = Item::new_i32_i32(cx, ItemId::LEATHER_SKIRT.id(), 1)?;
                        req_lvl = if !nn(&config(cx)?)?.old_skill_defs(cx)? { 10 } else { 5 };
                        exp = 80;
                    }
                    _ => {
                        return Ok(());
                    }
                }
            }
            _ => {
                return Ok(());
            }
        }
        let mut repeat: i32 = 1;
        if nn(&config(cx)?)?.batch_progression(cx)? {
            repeat = player.get_carried_items(cx)?.get_inventory(cx)?.count_id(
                cx,
                leather.get_catalog_id(cx)?,
                Some(false),
            )?;
        }
        startbatch(cx, repeat)?;
        self.batch_leather(cx, player, leather, result, req_lvl, exp).await?;
        Ok(())
    }
    pub async fn batch_leather(
        &self,
        cx: &Cx,
        player: Player,
        leather: Item,
        result: Item,
        req_lvl: i32,
        exp: i32,
    ) -> Result<()> {
        if !can_receive(cx, player, result)? {
            player.message(cx, Some("Your client does not support the desired object"))?;
            return Ok(());
        }
        if player.get_skills(cx)?.get_level(cx, skill::crafting(cx)?.id(cx)?)? < req_lvl {
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some(&format!(
                    "You need to have a crafting of level {} or higher to make {}",
                    req_lvl,
                    nn(&result.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?
                )),
            )?;
            return Ok(());
        }
        if self.check_fatigue(cx, player)? {
            return Ok(());
        }
        let item: Option<Item> = player.get_carried_items(cx)?.get_inventory(cx)?.get(
            cx,
            player.get_carried_items(cx)?.get_inventory(cx)?.get_last_index_by_id(
                cx,
                leather.get_catalog_id(cx)?,
                Some(false),
            )?,
        )?;
        if item.is_none() {
            return Ok(());
        }
        let _ = player.get_carried_items(cx)?.remove(cx, item)?;
        delay_none(cx).await?;
        // On the reel's fifth use the thread is the payment's other part, and may be gone by the end of the wait: the leather taken comes back, a deliberate deviation (design §2, U182).
        if (player.get_cache(cx)?.has_key(cx, Some("part_reel_thread"))?
            && (player.get_cache(cx)?.get_int(cx, "part_reel_thread")? >= 4))
            && (player.get_carried_items(cx)?.get_inventory(cx)?.count_id(cx, ItemId::THREAD.id(), Some(false))? <= 0)
        {
            give(cx, Some(player), leather.get_catalog_id(cx)?, 1)?;
            return Ok(());
        }
        player.message(
            cx,
            Some(&format!("You make some {}", nn(&result.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?)),
        )?;
        let _ = player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(result))?;
        player.inc_exp(cx, skill::crafting(cx)?.id(cx)?, exp, true)?;
        // A reel of thread accounts for 5 uses
        if !player.get_cache(cx)?.has_key(cx, Some("part_reel_thread"))? {
            player.get_cache(cx)?.set(cx, "part_reel_thread", 1)?;
        } else {
            let parts: i32 = player.get_cache(cx)?.get_int(cx, "part_reel_thread")?;
            if parts >= 4 {
                player.message(cx, Some("You use up one of your reels of thread"))?;
                player.get_cache(cx)?.remove(cx, Some("part_reel_thread"))?;
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::THREAD.id())?))?;
                if player.get_carried_items(cx)?.get_inventory(cx)?.count_id(cx, ItemId::THREAD.id(), Some(false))? <= 0
                {
                    return Ok(());
                }
            } else {
                player.get_cache(cx)?.put(cx, "part_reel_thread", Obj::from(parts + 1))?;
            }
        }
        // Repeat
        updatebatch(cx)?;
        if (!ifinterrupted(cx)?) && (!isbatchcomplete(cx)?) {
            delay_none(cx).await?;
            Box::pin(self.batch_leather(cx, player, leather, result, req_lvl, exp)).await?;
        }
        Ok(())
    }
    pub async fn use_wool(&self, cx: &Cx, player: Player, wool_ball: Item, item: Item) -> Result<()> {
        let mut new_id: i32 = 0;
        match ItemId::get_by_id(cx, item.get_catalog_id(cx)?)? {
            ItemId::UNSTRUNG_HOLY_SYMBOL_OF_SARADOMIN => {
                new_id = ItemId::UNBLESSED_HOLY_SYMBOL.id();
            }
            ItemId::UNSTRUNG_UNHOLY_SYMBOL_OF_ZAMORAK => {
                new_id = ItemId::UNBLESSED_UNHOLY_SYMBOL_OF_ZAMORAK.id();
            }
            ItemId::UNSTRUNG_GOLD_AMULET => {
                new_id = ItemId::GOLD_AMULET.id();
            }
            ItemId::UNSTRUNG_SAPPHIRE_AMULET => {
                new_id = ItemId::SAPPHIRE_AMULET.id();
            }
            ItemId::UNSTRUNG_EMERALD_AMULET => {
                new_id = ItemId::EMERALD_AMULET.id();
            }
            ItemId::UNSTRUNG_RUBY_AMULET => {
                new_id = ItemId::RUBY_AMULET.id();
            }
            ItemId::UNSTRUNG_DIAMOND_AMULET => {
                new_id = ItemId::DIAMOND_AMULET.id();
            }
            ItemId::UNSTRUNG_DRAGONSTONE_AMULET => {
                new_id = ItemId::UNENCHANTED_DRAGONSTONE_AMULET.id();
            }
            _ => {
                return Ok(());
            }
        }
        let wool_amount: i32 = player.get_carried_items(cx)?.get_inventory(cx)?.count_id(
            cx,
            wool_ball.get_catalog_id(cx)?,
            Some(false),
        )?;
        let amulet_amount: i32 =
            player.get_carried_items(cx)?.get_inventory(cx)?.count_id(cx, item.get_catalog_id(cx)?, Some(false))?;
        let mut repeat: i32 = 1;
        if nn(&config(cx)?)?.batch_progression(cx)? {
            repeat = wool_amount.min(amulet_amount);
        }
        startbatch(cx, repeat)?;
        self.batch_string(cx, player, Some(item), Some(wool_ball), new_id).await?;
        Ok(())
    }
    pub async fn batch_string(
        &self,
        cx: &Cx,
        player: Player,
        mut item: Option<Item>,
        mut wool_ball: Option<Item>,
        new_id: i32,
    ) -> Result<()> {
        item = player.get_carried_items(cx)?.get_inventory(cx)?.get(
            cx,
            player.get_carried_items(cx)?.get_inventory(cx)?.get_last_index_by_id(
                cx,
                nn(&item)?.get_catalog_id(cx)?,
                Some(false),
            )?,
        )?;
        wool_ball = player.get_carried_items(cx)?.get_inventory(cx)?.get(
            cx,
            player.get_carried_items(cx)?.get_inventory(cx)?.get_last_index_by_id(
                cx,
                nn(&wool_ball)?.get_catalog_id(cx)?,
                Some(false),
            )?,
        )?;
        if item.is_none() || wool_ball.is_none() {
            return Ok(());
        }
        let _ = player.get_carried_items(cx)?.remove(cx, wool_ball)?;
        let _ = player.get_carried_items(cx)?.remove(cx, item)?;
        player.message(
            cx,
            Some(&format!(
                "You put some string on your {}",
                fastrsc_java::string::to_lower_case(
                    &nn(&nn(&item)?.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?
                )
            )),
        )?;
        let _ = player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(Item::new(cx, new_id)?))?;
        delay_none(cx).await?;
        // Repeat
        updatebatch(cx)?;
        if (!ifinterrupted(cx)?) && (!isbatchcomplete(cx)?) {
            delay_none(cx).await?;
            Box::pin(self.batch_string(cx, player, item, wool_ball, new_id)).await?;
        }
        Ok(())
    }
    pub async fn use_water(&self, cx: &Cx, player: Player, water: Item, item: Item) -> Result<()> {
        let mut repeat: i32 = 1;
        if nn(&config(cx)?)?.batch_progression(cx)? {
            repeat = player
                .get_carried_items(cx)?
                .get_inventory(cx)?
                .count_id(cx, water.get_catalog_id(cx)?, Some(false))?
                .min(player.get_carried_items(cx)?.get_inventory(cx)?.count_id(
                    cx,
                    item.get_catalog_id(cx)?,
                    Some(false),
                )?);
        }
        startbatch(cx, repeat)?;
        self.batch_water_clay(cx, player, Some(water), Some(item)).await?;
        Ok(())
    }
    pub async fn batch_water_clay(
        &self,
        cx: &Cx,
        player: Player,
        mut water: Option<Item>,
        mut item: Option<Item>,
    ) -> Result<()> {
        let jug_id: i32 = formulae::get_empty_jug(cx, nn(&water)?.get_catalog_id(cx)?)?;
        if jug_id == (-1) {
            return Ok(());
        }
        water = player.get_carried_items(cx)?.get_inventory(cx)?.get(
            cx,
            player.get_carried_items(cx)?.get_inventory(cx)?.get_last_index_by_id(
                cx,
                nn(&water)?.get_catalog_id(cx)?,
                Some(false),
            )?,
        )?;
        item = player.get_carried_items(cx)?.get_inventory(cx)?.get(
            cx,
            player.get_carried_items(cx)?.get_inventory(cx)?.get_last_index_by_id(
                cx,
                nn(&item)?.get_catalog_id(cx)?,
                Some(false),
            )?,
        )?;
        if water.is_none() || item.is_none() {
            return Ok(());
        }
        let _ = player.get_carried_items(cx)?.remove(cx, water)?;
        let _ = player.get_carried_items(cx)?.remove(cx, item)?;
        let _ = player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(Item::new(cx, jug_id)?))?;
        let _ =
            player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(Item::new(cx, ItemId::SOFT_CLAY.id())?))?;
        player.message(cx, Some("You mix the clay and water"))?;
        delay(cx, 2).await?;
        player.message(cx, Some("You now have some soft workable clay"))?;
        // Repeat
        updatebatch(cx)?;
        if (!ifinterrupted(cx)?) && (!isbatchcomplete(cx)?) {
            delay_none(cx).await?;
            Box::pin(self.batch_water_clay(cx, player, water, item)).await?;
        }
        Ok(())
    }
    pub fn pottery_item_name(&self, cx: &Cx, raw_name: String) -> Result<String> {
        let uncap_name: String = fastrsc_java::string::to_lower_case(&raw_name);
        if uncap_name.starts_with("unfired ") {
            return Ok(text::substring_from(&uncap_name, 8)?);
        }
        return Ok(uncap_name.clone());
    }
    pub fn check_fatigue(&self, cx: &Cx, player: Player) -> Result<bool> {
        if (nn(&config(cx)?)?.want_fatigue(cx)? && (nn(&config(cx)?)?.stop_skilling_fatigued(cx)? >= 2))
            && (player.get_fatigue(cx)? >= player.max_fatigue(cx)?)
        {
            player.message(cx, Some("You are too tired to craft"))?;
            return Ok(true);
        }
        return Ok(false);
    }
}
impl UseInvTrigger for Crafting {
    fn on_use_inv<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item1: Item,
        item2: Item,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let item1_id: i32 = item1.get_catalog_id(cx)?;
            let item2_id: i32 = item2.get_catalog_id(cx)?;
            let carried_items: CarriedItems = player.get_carried_items(cx)?;
            let inventory: Inventory = carried_items.get_inventory(cx)?;
            if item1_id == ItemId::CHISEL.id() {
                self.do_cut_gem(cx, player, item1, item2).await?;
            } else if item2_id == ItemId::CHISEL.id() {
                self.do_cut_gem(cx, player, item2, item1).await?;
            } else if item1_id == ItemId::GLASSBLOWING_PIPE.id() {
                self.do_glass_blowing(cx, player, item1, item2).await?;
            } else if item2_id == ItemId::GLASSBLOWING_PIPE.id() {
                self.do_glass_blowing(cx, player, item2, item1).await?;
            } else if item1_id == ItemId::NEEDLE.id() {
                if (item2_id == ItemId::TEDDY_HEAD.id()) || (item2_id == ItemId::TEDDY_BOTTOM.id()) {
                    self.make_teddy(cx, player, inventory, carried_items)?;
                } else {
                    self.make_leather(cx, player, item1, item2).await?;
                }
            } else if item2_id == ItemId::NEEDLE.id() {
                if (item1_id == ItemId::TEDDY_HEAD.id()) || (item1_id == ItemId::TEDDY_BOTTOM.id()) {
                    self.make_teddy(cx, player, inventory, carried_items)?;
                } else {
                    self.make_leather(cx, player, item2, item1).await?;
                }
            } else if item1_id == ItemId::BALL_OF_WOOL.id() {
                self.use_wool(cx, player, item1, item2).await?;
            } else if item2_id == ItemId::BALL_OF_WOOL.id() {
                self.use_wool(cx, player, item2, item1).await?;
            } else if ((item1_id == ItemId::BUCKET_OF_WATER.id()) || (item1_id == ItemId::JUG_OF_WATER.id()))
                && (item2_id == ItemId::CLAY.id())
            {
                self.use_water(cx, player, item1, item2).await?;
            } else if ((item2_id == ItemId::BUCKET_OF_WATER.id()) || (item2_id == ItemId::JUG_OF_WATER.id()))
                && (item1_id == ItemId::CLAY.id())
            {
                self.use_water(cx, player, item2, item1).await?;
            } else if ((item1_id == ItemId::MOLTEN_GLASS.id()) && (item2_id == ItemId::LENS_MOULD.id()))
                || ((item1_id == ItemId::LENS_MOULD.id()) && (item2_id == ItemId::MOLTEN_GLASS.id()))
            {
                if (get_quest_stage_player_i32(
                    cx,
                    player,
                    fastrsc_content_api::api::constants::quests::OBSERVATORY_QUEST,
                )? >= 0)
                    && (get_quest_stage_player_i32(
                        cx,
                        player,
                        fastrsc_content_api::api::constants::quests::OBSERVATORY_QUEST,
                    )? < 5)
                {
                    say(cx, Some(player), None, &["Perhaps I should speak to the professor first"]).await?;
                    return Ok(());
                }
                if get_current_level(cx, Some(player), skill::crafting(cx)?.id(cx)?)? < 10 {
                    player.message(cx, Some("Sorry, you need a crafting level"))?;
                    player.message(cx, Some("Of 10 or above to use this object"))?;
                    //Authentically bugged and wouldn't stop the player from actually making the lens.
                }
                if carried_items.remove(cx, Some(Item::new(cx, ItemId::MOLTEN_GLASS.id())?))? > ((-1) as i64) {
                    player.message(cx, Some("You pour the molten glass into the mould"))?;
                    player.message(cx, Some("And clasp it together"))?;
                    player.message(cx, Some("It produces a small convex glass disc"))?;
                    let _ = inventory.add(cx, Some(Item::new(cx, ItemId::LENS.id())?))?;
                }
            } else {
                player.message(cx, Some("Nothing interesting happens"))?;
            }
            Ok(())
        })
    }
    fn block_use_inv(&self, cx: &Cx, player: Player, inv_index: i32, item1: Item, item2: Item) -> Result<bool> {
        let gem_def: Option<ItemGemDef> = player
            .get_world(cx)?
            .get_server(cx)?
            .get_entity_handler(cx)?
            .get_item_gem_def(cx, item1.get_catalog_id(cx)?)?;
        let gem_def2: Option<ItemGemDef> = player
            .get_world(cx)?
            .get_server(cx)?
            .get_entity_handler(cx)?
            .get_item_gem_def(cx, item2.get_catalog_id(cx)?)?;
        let item1_id: i32 = item1.get_catalog_id(cx)?;
        let item2_id: i32 = item2.get_catalog_id(cx)?;
        if (item1_id == ItemId::CHISEL.id()) && (gem_def.is_some() || gem_def2.is_some()) {
            return Ok(true);
        } else if (item2_id == ItemId::CHISEL.id()) && (gem_def.is_some() || gem_def2.is_some()) {
            return Ok(true);
        } else if (item1_id == ItemId::CHISEL.id()) && (item2_id == ItemId::KING_BLACK_DRAGON_SCALE.id()) {
            return Ok(true);
        } else if (item2_id == ItemId::CHISEL.id()) && (item1_id == ItemId::KING_BLACK_DRAGON_SCALE.id()) {
            return Ok(true);
        } else if item1_id == ItemId::GLASSBLOWING_PIPE.id() {
            return Ok(true);
        } else if item2_id == ItemId::GLASSBLOWING_PIPE.id() {
            return Ok(true);
        } else if item1_id == ItemId::NEEDLE.id() {
            return Ok(true);
        } else if item2_id == ItemId::NEEDLE.id() {
            return Ok(true);
        } else if item1_id == ItemId::BALL_OF_WOOL.id() {
            return Ok(true);
        } else if item2_id == ItemId::BALL_OF_WOOL.id() {
            return Ok(true);
        } else if ((item1_id == ItemId::BUCKET_OF_WATER.id()) || (item1_id == ItemId::JUG_OF_WATER.id()))
            && (item2_id == ItemId::CLAY.id())
        {
            return Ok(true);
        } else if ((item2_id == ItemId::BUCKET_OF_WATER.id()) || (item2_id == ItemId::JUG_OF_WATER.id()))
            && (item1_id == ItemId::CLAY.id())
        {
            return Ok(true);
        } else {
            return Ok(((item1_id == ItemId::MOLTEN_GLASS.id()) && (item2_id == ItemId::LENS_MOULD.id()))
                || ((item1_id == ItemId::LENS_MOULD.id()) && (item2_id == ItemId::MOLTEN_GLASS.id())));
        }
    }
}
impl UseLocTrigger for Crafting {
    fn on_use_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if !self.crafting_checks(cx, obj, item, player)? {
                return Ok(());
            }
            self.begin_crafting(cx, item, player).await?;
            Ok(())
        })
    }
    fn block_use_loc(&self, cx: &Cx, player: Player, obj: GameObject, item: Item) -> Result<bool> {
        return Ok(self.crafting_type_checks(cx, obj, item, player)?);
    }
}
// "You need a Holy symbol mould to make a holy symbol!"
