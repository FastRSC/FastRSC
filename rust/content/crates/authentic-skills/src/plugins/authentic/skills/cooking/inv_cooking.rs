// Translated from fastrsc/content/plugins/authentic/skills/cooking/InvCooking.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi_player_strs;
use fastrsc_content_api::api::plugins::triggers::use_inv_trigger::UseInvTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
use fastrsc_content_api::api::util::rsc::formulae;
use fastrsc_content_api::api::util::rsc::math_util;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct InvCooking {
    me: Weak<InvCooking>,
}
impl InvCooking {
    pub fn new(cx: &Cx) -> Result<Rc<InvCooking>> {
        Ok(Rc::new_cyclic(|me| InvCooking { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<InvCooking> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn handle_combine_cooking(&self, cx: &Cx, player: Player, item_one: Item, item_two: Item) -> Result<()> {
        let mut combine: Option<CombineCooking> = None;
        // Pizza order matters!
        if ((item_one.get_catalog_id(cx)? == ItemId::PIZZA_BASE.id())
            || (item_two.get_catalog_id(cx)? == ItemId::PIZZA_BASE.id()))
            && ((item_one.get_catalog_id(cx)? == ItemId::CHEESE.id())
                || (item_two.get_catalog_id(cx)? == ItemId::CHEESE.id()))
        {
            player.player_server_message(cx, MessageType::QUEST, Some("I should add the tomato first"))?;
            return Ok(());
        }
        for c in CombineCooking::values().to_vec() {
            if c.is_valid(cx, item_one.get_catalog_id(cx)?, item_two.get_catalog_id(cx)?)? {
                combine = Some(c);
            }
        }
        if player.get_skills(cx)?.get_level(cx, skill::cooking(cx)?.id(cx)?)?
            < nn(&combine)?.d(cx)?.required_level.get()
        {
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some(&format!("You need level {} cooking to do this", nn(&combine)?.d(cx)?.required_level.get())),
            )?;
            return Ok(());
        }
        if (((nn(&combine)?.d(cx)?.result_item.get() == ItemId::TOMATO_MIXTURE.id())
            || (nn(&combine)?.d(cx)?.result_item.get() == ItemId::ONION_MIXTURE.id()))
            || (nn(&combine)?.d(cx)?.result_item.get() == ItemId::ONION_AND_TOMATO_MIXTURE.id()))
            || (nn(&combine)?.d(cx)?.result_item.get() == ItemId::TASTY_UGTHANKI_KEBAB.id())
        {
            if !player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::KNIFE.id())? {
                // No knife
                player.message(cx, Some("You need a knife in order to cut this"))?;
                return Ok(());
            }
        }
        if (player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, nn(&combine)?.d(cx)?.item_id.get())?))?
            != ((-1) as i64))
            && (player
                .get_carried_items(cx)?
                .remove(cx, Some(Item::new(cx, nn(&combine)?.d(cx)?.item_id_other.get())?))?
                != ((-1) as i64))
        {
            // Check for tasty kebab failure
            if (nn(&combine)?.d(cx)?.result_item.get() == ItemId::TASTY_UGTHANKI_KEBAB.id())
                && (data_conversions::random(cx, 0, 31)? < 1)
            {
                give(cx, Some(player), ItemId::UGTHANKI_KEBAB.id(), 1)?;
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some("You make a dodgy looking ugthanki kebab"),
                )?;
                return Ok(());
            }
            if nn(&nn(&combine)?.d(cx)?.messages.get())?.len() > 1 {
                mes(cx, &[nn(&nn(&combine)?.d(cx)?.messages.get())?.get(0)?.as_str()])?;
            } else {
                player.message(cx, Some(&nn(&nn(&combine)?.d(cx)?.messages.get())?.get(0)?))?;
            }
            give(cx, Some(player), nn(&combine)?.d(cx)?.result_item.get(), 1)?;
            player.inc_exp(cx, skill::cooking(cx)?.id(cx)?, nn(&combine)?.d(cx)?.experience.get(), true)?;
            if nn(&nn(&combine)?.d(cx)?.messages.get())?.len() > 1 {
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some(&nn(&nn(&combine)?.d(cx)?.messages.get())?.get(1)?),
                )?;
            }
            if nn(&nn(&combine)?.d(cx)?.messages.get())?.len() > 2 {
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some(&nn(&nn(&combine)?.d(cx)?.messages.get())?.get(2)?),
                )?;
            }
        }
        Ok(())
    }
    pub fn is_valid_cooking(&self, cx: &Cx, item_one: Item, item_two: Item) -> Result<bool> {
        for c in CombineCooking::values().to_vec() {
            if c.is_valid(cx, item_one.get_catalog_id(cx)?, item_two.get_catalog_id(cx)?)? {
                return Ok(true);
            }
        }
        return Ok(false);
    }
    pub fn is_water_item(&self, cx: &Cx, item: Item) -> Result<bool> {
        return Ok((item.get_catalog_id(cx)? == ItemId::BUCKET_OF_WATER.id())
            || (item.get_catalog_id(cx)? == ItemId::JUG_OF_WATER.id()));
    }
}
impl UseInvTrigger for InvCooking {
    fn on_use_inv<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item1: Item,
        item2: Item,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            // Cake
            if (item1.get_catalog_id(cx)? == ItemId::CAKE_TIN.id())
                || (item2.get_catalog_id(cx)? == ItemId::CAKE_TIN.id())
            {
                if (((((item1.get_catalog_id(cx)? == ItemId::EGG.id())
                    || (item2.get_catalog_id(cx)? == ItemId::EGG.id()))
                    || (item1.get_catalog_id(cx)? == ItemId::MILK.id()))
                    || (item2.get_catalog_id(cx)? == ItemId::MILK.id()))
                    || (item1.get_catalog_id(cx)? == ItemId::POT_OF_FLOUR.id()))
                    || (item2.get_catalog_id(cx)? == ItemId::POT_OF_FLOUR.id())
                {
                    if player.get_skills(cx)?.get_level(cx, skill::cooking(cx)?.id(cx)?)? < 40 {
                        player.message(cx, Some("You need level 40 cooking to do this"))?;
                        return Ok(());
                    }
                    if ((player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::EGG.id())?
                        && player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::MILK.id())?)
                        && player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::POT_OF_FLOUR.id())?)
                        && player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::CAKE_TIN.id())?
                    {
                        if (((player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::EGG.id())?))?
                            > ((-1) as i64))
                            && (player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::MILK.id())?))?
                                > ((-1) as i64)))
                            && (player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::POT_OF_FLOUR.id())?))?
                                > ((-1) as i64)))
                            && (player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::CAKE_TIN.id())?))?
                                > ((-1) as i64))
                        {
                            let _ = player
                                .get_carried_items(cx)?
                                .get_inventory(cx)?
                                .add(cx, Some(Item::new(cx, ItemId::POT.id())?))?;
                            let _ = player
                                .get_carried_items(cx)?
                                .get_inventory(cx)?
                                .add(cx, Some(Item::new(cx, ItemId::UNCOOKED_CAKE.id())?))?;
                            player.player_server_message(
                                cx,
                                MessageType::QUEST,
                                Some("You mix some milk, flour, and egg together into a cake mixture"),
                            )?;
                        }
                    } else {
                        if !player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::EGG.id())? {
                            // Egg
                            player.player_server_message(
                                cx,
                                MessageType::QUEST,
                                Some("I also need an egg to make a cake"),
                            )?;
                        } else if !player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::MILK.id())? {
                            // Milk
                            player.player_server_message(
                                cx,
                                MessageType::QUEST,
                                Some("I also need some milk to make a cake"),
                            )?;
                        } else if !player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::POT_OF_FLOUR.id())? {
                            // Flour
                            player.player_server_message(
                                cx,
                                MessageType::QUEST,
                                Some("I also need some flour to make a cake"),
                            )?;
                        }
                    }
                }
                return Ok(());
            }
            // Wine
            if ((item1.get_catalog_id(cx)? == ItemId::GRAPES.id())
                && (item2.get_catalog_id(cx)? == ItemId::JUG_OF_WATER.id()))
                || ((item1.get_catalog_id(cx)? == ItemId::JUG_OF_WATER.id())
                    && (item2.get_catalog_id(cx)? == ItemId::GRAPES.id()))
            {
                if player.get_config(cx)?.fermented_wine(cx)?
                    || ((player.get_config(cx)?.restrict_item_id(cx)? >= 0)
                        && (player.get_config(cx)?.restrict_item_id(cx)? < ItemId::CHEESE.id()))
                {
                    // The trigger's item is still carried at the plugin's first run (design §2, U178).
                    let _ =
                        player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::JUG_OF_WATER.id())?))?;
                    let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::GRAPES.id())?))?;
                    delay(cx, 5).await?;
                    player.player_server_message(cx, MessageType::QUEST, Some("You add some grapes to the jug"))?;
                    //unknown message
                    let _ = player
                        .get_carried_items(cx)?
                        .get_inventory(cx)?
                        .add(cx, Some(Item::new(cx, ItemId::BAD_OR_UNFERMENTED_WINE.id())?))?;
                    return Ok(());
                }
                if player.get_skills(cx)?.get_level(cx, skill::cooking(cx)?.id(cx)?)? < 35 {
                    player.message(cx, Some("You need level 35 cooking to do this"))?;
                    return Ok(());
                }
                if player.get_carried_items(cx)?.get_inventory(cx)?.contains(cx, item1)?
                    && player.get_carried_items(cx)?.get_inventory(cx)?.contains(cx, item2)?
                {
                    if player.get_skills(cx)?.get_level(cx, skill::cooking(cx)?.id(cx)?)? < 35 {
                        player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("You need level 35 cooking to do this"),
                        )?;
                        return Ok(());
                    }
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some("You squeeze the grapes into the jug"),
                    )?;
                    // The trigger's item is still carried at the plugin's first run (design §2, U178).
                    let _ =
                        player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::JUG_OF_WATER.id())?))?;
                    let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::GRAPES.id())?))?;
                    delay(cx, 5).await?;
                    if formulae::good_wine(cx, player.get_skills(cx)?.get_level(cx, skill::cooking(cx)?.id(cx)?)?)? {
                        player.player_server_message(cx, MessageType::QUEST, Some("You make some nice wine"))?;
                        let _ = player
                            .get_carried_items(cx)?
                            .get_inventory(cx)?
                            .add(cx, Some(Item::new(cx, ItemId::WINE.id())?))?;
                        player.inc_exp(cx, skill::cooking(cx)?.id(cx)?, 440, true)?;
                    } else {
                        player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("You accidentally make some bad wine"),
                        )?;
                        let _ = player
                            .get_carried_items(cx)?
                            .get_inventory(cx)?
                            .add(cx, Some(Item::new(cx, ItemId::BAD_OR_UNFERMENTED_WINE.id())?))?;
                    }
                }
            // Dough
            } else if (self.is_water_item(cx, item1)? && (item2.get_catalog_id(cx)? == ItemId::POT_OF_FLOUR.id()))
                || ((item1.get_catalog_id(cx)? == ItemId::POT_OF_FLOUR.id()) && self.is_water_item(cx, item2)?)
            {
                let water_container: i32 = if self.is_water_item(cx, item1)? {
                    item1.get_catalog_id(cx)?
                } else {
                    item2.get_catalog_id(cx)?
                };
                player.message(cx, Some("What would you like to make?"))?;
                let options: List<String> = List::new();
                let max_item_id: i32 = player.get_config(cx)?.restrict_item_id(cx)?;
                options.add("Bread dough".to_string());
                if math_util::max_unsigned(cx, max_item_id, ItemId::PASTRY_DOUGH.id())? == max_item_id {
                    options.add("Pastry dough".to_string());
                }
                if math_util::max_unsigned(cx, max_item_id, ItemId::PIZZA_BASE.id())? == max_item_id {
                    options.add("Pizza dough".to_string());
                }
                if math_util::max_unsigned(cx, max_item_id, ItemId::UNCOOKED_PITTA_BREAD.id())? == max_item_id {
                    options.add("Pitta dough".to_string());
                }
                let final_options: Arr<Option<String>> = Arr::filled(options.size(), None)?;
                let option: i32 =
                    multi_player_strs(cx, player, &options.to_array_into(&final_options).to_vec()).await?;
                if (option < 0) || (option > final_options.len()) {
                    return Ok(());
                }
                let mut product_id: i32 = -1;
                if option == 0 {
                    product_id = ItemId::BREAD_DOUGH.id();
                } else if option == 1 {
                    product_id = ItemId::PASTRY_DOUGH.id();
                } else if option == 2 {
                    product_id = ItemId::PIZZA_BASE.id();
                } else if option == 3 {
                    product_id = ItemId::UNCOOKED_PITTA_BREAD.id();
                    if !nn(&config(cx)?)?.member_world(cx)? {
                        player.message(cx, Some("This feature is members only"))?;
                        return Ok(());
                    }
                }
                if ((player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, water_container)?))? != ((-1) as i64))
                    && (player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::POT_OF_FLOUR.id())?))?
                        != ((-1) as i64)))
                    && (product_id > (-1))
                {
                    let mut empty_container: i32 = 0;
                    if water_container == ItemId::BUCKET_OF_WATER.id() {
                        empty_container = ItemId::BUCKET.id();
                    } else if water_container == ItemId::JUG_OF_WATER.id() {
                        empty_container = ItemId::JUG.id();
                    }
                    give(cx, Some(player), ItemId::POT.id(), 1)?;
                    give(cx, Some(player), empty_container, 1)?;
                    give(cx, Some(player), product_id, 1)?;
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some(&format!(
                            "You mix the water and flour to make some {}",
                            fastrsc_java::string::to_lower_case(
                                &nn(&Item::new_i32_i32(cx, product_id, 1)?.get_def(cx, player.get_world(cx)?)?)?
                                    .get_name(cx)?
                            )
                        )),
                    )?;
                }
            } else if self.is_valid_cooking(cx, item1, item2)? {
                self.handle_combine_cooking(cx, player, item1, item2)?;
            }
            Ok(())
        })
    }
    fn block_use_inv(&self, cx: &Cx, player: Player, inv_index: i32, item1: Item, item2: Item) -> Result<bool> {
        if (item1.get_catalog_id(cx)? == ItemId::CAKE_TIN.id()) || (item2.get_catalog_id(cx)? == ItemId::CAKE_TIN.id())
        {
            return Ok(true);
        }
        if ((item1.get_catalog_id(cx)? == ItemId::GRAPES.id())
            && (item2.get_catalog_id(cx)? == ItemId::JUG_OF_WATER.id()))
            || ((item1.get_catalog_id(cx)? == ItemId::JUG_OF_WATER.id())
                && (item2.get_catalog_id(cx)? == ItemId::GRAPES.id()))
        {
            return Ok(true);
        }
        if (self.is_water_item(cx, item1)? && (item2.get_catalog_id(cx)? == ItemId::POT_OF_FLOUR.id()))
            || ((item1.get_catalog_id(cx)? == ItemId::POT_OF_FLOUR.id()) && self.is_water_item(cx, item2)?)
        {
            return Ok(true);
        }
        return Ok(self.is_valid_cooking(cx, item1, item2)?);
    }
}
java_enum!(CombineCooking {
    OOMLIE_MEAT_PARCEL,
    TOMATO_MIX,
    TOMATO_ONION_MIX,
    ONION_MIX,
    ONION_TOMATO_MIX,
    UGTHANKI_MIX,
    TASTY_UGTHANKI_KEBAB,
    INCOMPLETE_STEW,
    INCOMPLETE_STEW_MEAT,
    UNCOOKED_STEW_MEAT,
    UNCOOKED_STEW,
    UNCOOKED_CURRY,
    PIE_SHELL,
    UNCOOKED_APPLEPIE,
    UNCOOKED_MEATPIE,
    UNCOOKED_REDBERRYPIE,
    CHOCOLATE_CAKE,
    INCOMPLETE_PIZZA,
    UNCOOKED_PIZZA,
    MEAT_PIZZA,
    ANCHOVIE_PIZZA,
    PINEAPPLERINGS_PIZZA,
    PINEAPPLECHUNCKS_PIZZA,
    FLOUR_POT
});
/// The fields of a constant of `CombineCooking`.
pub struct CombineCookingData {
    pub item_id: Field<i32>,
    pub item_id_other: Field<i32>,
    pub result_item: Field<i32>,
    pub experience: Field<i32>,
    pub required_level: Field<i32>,
    pub messages: Field<Option<Arr<String>>>,
}
/// The constants' fields in declaration order, one set per world: made at first use, as the enum's class is initialized.
pub struct CombineCookingConstants(Vec<Rc<CombineCookingData>>);
impl Statics for CombineCookingConstants {
    fn init(cx: &Cx) -> Result<Self> {
        Ok(CombineCookingConstants(vec![
            CombineCooking::make(
                cx,
                ItemId::RAW_OOMLIE_MEAT.id(),
                ItemId::PALM_TREE_LEAF.id(),
                ItemId::RAW_OOMLIE_MEAT_PARCEL.id(),
                40,
                50,
                arr![
                    "You carefully construct a small parcel out of the palm leaf.".to_string(),
                    "You place the delicate Oomlie meat inside.".to_string(),
                    "The palm leaf should protect the meat from being burnt.".to_string(),
                ],
            )?,
            CombineCooking::make(
                cx,
                ItemId::TOMATO.id(),
                ItemId::BOWL.id(),
                ItemId::TOMATO_MIXTURE.id(),
                0,
                58,
                arr!["You cut the tomato into the bowl".to_string(),],
            )?,
            CombineCooking::make(
                cx,
                ItemId::ONION.id(),
                ItemId::TOMATO_MIXTURE.id(),
                ItemId::ONION_AND_TOMATO_MIXTURE.id(),
                0,
                58,
                arr!["You cut the onion into the tomato mixture".to_string(),],
            )?,
            CombineCooking::make(
                cx,
                ItemId::ONION.id(),
                ItemId::BOWL.id(),
                ItemId::ONION_MIXTURE.id(),
                0,
                58,
                arr!["You cut the onion into the bowl".to_string(),],
            )?,
            CombineCooking::make(
                cx,
                ItemId::TOMATO.id(),
                ItemId::ONION_MIXTURE.id(),
                ItemId::ONION_AND_TOMATO_MIXTURE.id(),
                0,
                58,
                arr!["You cut the tomato into the onion mixture".to_string(),],
            )?,
            CombineCooking::make(
                cx,
                ItemId::COOKED_UGTHANKI_MEAT.id(),
                ItemId::ONION_AND_TOMATO_MIXTURE.id(),
                ItemId::ONION_AND_TOMATO_AND_UGTHANKI_MIX.id(),
                0,
                58,
                arr!["You cut the ugthanki meat into the tomato and onion mixture".to_string(),],
            )?,
            CombineCooking::make(
                cx,
                ItemId::ONION_AND_TOMATO_AND_UGTHANKI_MIX.id(),
                ItemId::PITTA_BREAD.id(),
                ItemId::TASTY_UGTHANKI_KEBAB.id(),
                480,
                58,
                arr!["You make a delicious ugthanki kebab".to_string(),],
            )?,
            CombineCooking::make(
                cx,
                ItemId::POTATO.id(),
                ItemId::BOWL_OF_WATER.id(),
                ItemId::INCOMPLETE_STEW_POTATO.id(),
                0,
                25,
                arr!["You cut up the potato and put it into the bowl".to_string(),],
            )?,
            CombineCooking::make(
                cx,
                ItemId::COOKEDMEAT.id(),
                ItemId::BOWL_OF_WATER.id(),
                ItemId::INCOMPLETE_STEW_MEAT.id(),
                0,
                25,
                arr!["You cut up the meat and put it into the bowl".to_string(),],
            )?,
            CombineCooking::make(
                cx,
                ItemId::POTATO.id(),
                ItemId::INCOMPLETE_STEW_MEAT.id(),
                ItemId::UNCOOKED_STEW.id(),
                0,
                25,
                arr!["You cut up the potato and put it into the stew".to_string(),],
            )?,
            CombineCooking::make(
                cx,
                ItemId::COOKEDMEAT.id(),
                ItemId::INCOMPLETE_STEW_POTATO.id(),
                ItemId::UNCOOKED_STEW.id(),
                0,
                25,
                arr!["You cut up the meat and put it into the stew".to_string(),],
            )?,
            CombineCooking::make(
                cx,
                ItemId::SPICE.id(),
                ItemId::UNCOOKED_STEW.id(),
                ItemId::UNCOOKED_CURRY.id(),
                0,
                60,
                arr!["You add spice to the stew and make a curry".to_string(),],
            )?,
            CombineCooking::make(
                cx,
                ItemId::PASTRY_DOUGH.id(),
                ItemId::PIE_DISH.id(),
                ItemId::PIE_SHELL.id(),
                0,
                1,
                arr!["You put the dough in the pie dish to make a pie shell".to_string(),],
            )?,
            CombineCooking::make(
                cx,
                ItemId::PIE_SHELL.id(),
                ItemId::COOKING_APPLE.id(),
                ItemId::UNCOOKED_APPLE_PIE.id(),
                0,
                30,
                arr!["You fill your pie with apples".to_string(),],
            )?,
            CombineCooking::make(
                cx,
                ItemId::PIE_SHELL.id(),
                ItemId::COOKEDMEAT.id(),
                ItemId::UNCOOKED_MEAT_PIE.id(),
                0,
                20,
                arr!["You fill your pie with meat".to_string(),],
            )?,
            CombineCooking::make(
                cx,
                ItemId::PIE_SHELL.id(),
                ItemId::REDBERRIES.id(),
                ItemId::UNCOOKED_REDBERRY_PIE.id(),
                0,
                10,
                arr!["You fill your pie with redberries".to_string(),],
            )?,
            CombineCooking::make(
                cx,
                ItemId::CHOCOLATE_BAR.id(),
                ItemId::CAKE.id(),
                ItemId::CHOCOLATE_CAKE.id(),
                0,
                50,
                arr!["You make a chocolate cake!".to_string(),],
            )?,
            CombineCooking::make(
                cx,
                ItemId::PIZZA_BASE.id(),
                ItemId::TOMATO.id(),
                ItemId::INCOMPLETE_PIZZA.id(),
                0,
                35,
                arr!["You add tomato to the pizza".to_string(),],
            )?,
            CombineCooking::make(
                cx,
                ItemId::INCOMPLETE_PIZZA.id(),
                ItemId::CHEESE.id(),
                ItemId::UNCOOKED_PIZZA.id(),
                0,
                35,
                arr!["You add cheese to the pizza".to_string(),],
            )?,
            CombineCooking::make(
                cx,
                ItemId::COOKEDMEAT.id(),
                ItemId::PLAIN_PIZZA.id(),
                ItemId::MEAT_PIZZA.id(),
                0,
                45,
                arr!["You add the meat to the pizza".to_string(),],
            )?,
            CombineCooking::make(
                cx,
                ItemId::PLAIN_PIZZA.id(),
                ItemId::ANCHOVIES.id(),
                ItemId::ANCHOVIE_PIZZA.id(),
                0,
                55,
                arr!["You add the anchovies to the pizza".to_string(),],
            )?,
            CombineCooking::make(
                cx,
                ItemId::PLAIN_PIZZA.id(),
                ItemId::PINEAPPLE_RING.id(),
                ItemId::PINEAPPLE_PIZZA.id(),
                0,
                65,
                arr!["You add the pineapple to the pizza".to_string(),],
            )?,
            CombineCooking::make(
                cx,
                ItemId::PLAIN_PIZZA.id(),
                ItemId::PINEAPPLE_CHUNKS.id(),
                ItemId::PINEAPPLE_PIZZA.id(),
                0,
                65,
                arr!["You add the pineapple to the pizza".to_string(),],
            )?,
            CombineCooking::make(
                cx,
                ItemId::FLOUR.id(),
                ItemId::POT.id(),
                ItemId::POT_OF_FLOUR.id(),
                0,
                1,
                arr!["You put the flour in the pot".to_string(),],
            )?,
        ]))
    }
}
impl CombineCooking {
    fn make(
        cx: &Cx,
        item_one: i32,
        item_two: i32,
        result_item: i32,
        experience: i32,
        level: i32,
        messages: Arr<String>,
    ) -> Result<Rc<CombineCookingData>> {
        #[allow(unused_mut)]
        let mut this_item_id: i32 = 0;
        #[allow(unused_mut)]
        let mut this_item_id_other: i32 = 0;
        #[allow(unused_mut)]
        let mut this_result_item: i32 = 0;
        #[allow(unused_mut)]
        let mut this_experience: i32 = 0;
        #[allow(unused_mut)]
        let mut this_required_level: i32 = 0;
        #[allow(unused_mut)]
        let mut this_messages: Option<Arr<String>> = None;
        this_item_id = item_one;
        this_item_id_other = item_two;
        this_result_item = result_item;
        this_experience = experience;
        this_required_level = level;
        this_messages = Some(messages.clone());
        Ok(Rc::new(CombineCookingData {
            item_id: Field::new(this_item_id),
            item_id_other: Field::new(this_item_id_other),
            result_item: Field::new(this_result_item),
            experience: Field::new(this_experience),
            required_level: Field::new(this_required_level),
            messages: Field::new(this_messages),
        }))
    }
    /// This constant's fields.
    pub fn d(self, cx: &Cx) -> Result<Rc<CombineCookingData>> {
        Ok(cx.statics::<CombineCookingConstants>()?.0[self as usize].clone())
    }
    pub fn is_valid(self, cx: &Cx, i: i32, is: i32) -> Result<bool> {
        return Ok(((self.d(cx)?.item_id.get() == i) && (self.d(cx)?.item_id_other.get() == is))
            || ((self.d(cx)?.item_id_other.get() == i) && (self.d(cx)?.item_id.get() == is)));
    }
}
