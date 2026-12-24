// Translated from fastrsc/content/plugins/custom/skills/cooking/NewCookingRecipes.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::compare_items_ids;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifheld_player_i32;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi_player_strs;
use fastrsc_content_api::api::plugins::triggers::op_inv_trigger::OpInvTrigger;
use fastrsc_content_api::api::plugins::triggers::use_inv_trigger::UseInvTrigger;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_java::format::Arg;

pub struct NewCookingRecipes {
    me: Weak<NewCookingRecipes>,
    pub recipe_strings: Field<Arr<String>>,
}
impl NewCookingRecipes {
    pub fn new(cx: &Cx) -> Result<Rc<NewCookingRecipes>> {
        #[allow(unused_mut)]
        let mut this_recipe_strings: Arr<String> = arr![text::format(
            "%d-%d-%d-%d-%d",
            &[
                Arg::Int(ItemId::GIANT_CARP.id()),
                Arg::Int(ItemId::EDIBLE_SEAWEED.id()),
                Arg::Int(ItemId::GARLIC.id()),
                Arg::Int(ItemId::POTATO.id()),
                Arg::Int(ItemId::SPICE.id()),
            ]
        )?,];
        Ok(Rc::new_cyclic(|me| NewCookingRecipes { me: me.clone(), recipe_strings: Field::new(this_recipe_strings) }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<NewCookingRecipes> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn can_mix(&self, cx: &Cx, item_one: Item, item_two: Item) -> Result<bool> {
        if (item_one.get_catalog_id(cx)? == ItemId::PIE_SHELL.id())
            || (item_two.get_catalog_id(cx)? == ItemId::PIE_SHELL.id())
        {
            if (item_one.get_catalog_id(cx)? == ItemId::LILYS_PUMPKIN.id())
                || (item_two.get_catalog_id(cx)? == ItemId::LILYS_PUMPKIN.id())
            {
                return Ok(true);
            }
            if (((((((item_one.get_catalog_id(cx)? == ItemId::EGG.id())
                || (item_two.get_catalog_id(cx)? == ItemId::EGG.id()))
                || (item_one.get_catalog_id(cx)? == ItemId::MILK.id()))
                || (item_two.get_catalog_id(cx)? == ItemId::MILK.id()))
                || (item_one.get_catalog_id(cx)? == ItemId::PUMPKIN.id()))
                || (item_two.get_catalog_id(cx)? == ItemId::PUMPKIN.id()))
                || (item_one.get_catalog_id(cx)? == ItemId::WHITE_PUMPKIN.id()))
                || (item_two.get_catalog_id(cx)? == ItemId::WHITE_PUMPKIN.id())
            {
                return Ok(true);
            }
        }
        for hm in HarvestingMix::values().to_vec() {
            if hm.is_valid(cx, item_one.get_catalog_id(cx)?, item_two.get_catalog_id(cx)?)? {
                return Ok(true);
            }
        }
        return Ok(false);
    }
    pub async fn pour_mixture(&self, cx: &Cx, item: Item, player: Player) -> Result<()> {
        if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::BOWL_OF_WATER.id(), Some(false))? {
            let mut recipe: String = "".to_string();
            if player.get_cache(cx)?.has_key(cx, Some("harvesting_recipe"))? {
                recipe = player.get_cache(cx)?.get_string(cx, "harvesting_recipe")?;
            }
            if recipe.contains("!") {
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::BOWL_OF_WATER.id())?))?;
                let _ = player
                    .get_carried_items(cx)?
                    .get_inventory(cx)?
                    .add(cx, Some(Item::new(cx, ItemId::UNCOOKED_SEAWEED_SOUP.id())?))?;
                player.get_cache(cx)?.remove(cx, Some("harvesting_recipe"))?;
                mes(cx, &["you pour the contents and get some uncooked soup"])?;
            // the heating of uncooked soup handled with the cookingdef
            } else if !recipe.is_empty() {
                mes(cx, &["your mixture is still missing some contents"])?;
                let option: i32 = multi_player_strs(cx, player, &["Empty it", "Cancel"]).await?;
                if option == 0 {
                    player.message(cx, Some("but you decide to empty it"))?;
                    player.get_cache(cx)?.remove(cx, Some("harvesting_recipe"))?;
                }
            } else {
                mes(cx, &["you need to put some contents into the mixing bowl"])?;
            }
        } else {
            player.message(cx, Some("first you'll need a bowl with water to pour the mixture into"))?;
        }
        Ok(())
    }
    pub fn add_harvesting_recipe_cache(&self, cx: &Cx, player: Player, action_id: i32) -> Result<bool> {
        let mut recipe_string: String = "".to_string();
        // Get a stored recipe if one exists
        if player.get_cache(cx)?.has_key(cx, Some("harvesting_recipe"))? {
            recipe_string = format!("{}-", player.get_cache(cx)?.get_string(cx, "harvesting_recipe")?);
        }
        let action_string: String = format!("{}", action_id);
        recipe_string = format!("{}{}", recipe_string.clone(), action_string);
        for recipe in self.recipe_strings.get().to_vec() {
            if !recipe.contains(format!("{}", action_id).as_str()) {
                continue;
            }
            let chk_recipe_map: Map<String, i32> = Map::hash();
            let curr_recipe_map: Map<String, i32> = Map::hash();
            let mut toks: Arr<String> = text::split(&recipe, "-")?;
            // counts of ingredients for recipe
            for s in toks.to_vec() {
                chk_recipe_map.put(s.clone(), chk_recipe_map.get_or_default(&s.clone(), 0) + 1);
            }
            toks = text::split(&recipe_string, "-")?;
            // counts of current ingredients for recipe
            for tok in toks.to_vec() {
                curr_recipe_map.put(tok.clone(), curr_recipe_map.get_or_default(&tok.clone(), 0) + 1);
            }
            // Completed Mixture
            if curr_recipe_map.equals_map(&chk_recipe_map) {
                player.get_cache(cx)?.store_str_str(
                    cx,
                    Some("harvesting_recipe"),
                    Some(&format!("{}!", recipe_string)),
                )?;
                return Ok(true);
            } else {
                // In Progress
                if nn(&curr_recipe_map.get(&action_string.clone()))? <= nn(&chk_recipe_map.get(&action_string.clone()))?
                {
                    player.get_cache(cx)?.store_str_str(cx, Some("harvesting_recipe"), Some(&recipe_string))?;
                    return Ok(true);
                } else {
                    // Will exceed, prevent
                    return Ok(false);
                }
            }
        }
        return Ok(false);
    }
}
impl OpInvTrigger for NewCookingRecipes {
    fn on_op_inv<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item: Item,
        command: String,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if item.get_catalog_id(cx)? == ItemId::MIXING_BOWL.id() {
                self.pour_mixture(cx, item, player).await?;
            }
            Ok(())
        })
    }
    fn block_op_inv(&self, cx: &Cx, player: Player, inv_index: i32, item: Item, command: String) -> Result<bool> {
        return Ok(item.get_catalog_id(cx)? == ItemId::MIXING_BOWL.id());
    }
}
impl UseInvTrigger for NewCookingRecipes {
    fn block_use_inv(&self, cx: &Cx, player: Player, inv_index: i32, item1: Item, item2: Item) -> Result<bool> {
        return Ok(self.can_mix(cx, item1, item2)?);
    }
    fn on_use_inv<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item1: Item,
        item2: Item,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (item1.get_catalog_id(cx)? == ItemId::PIE_SHELL.id())
                || (item2.get_catalog_id(cx)? == ItemId::PIE_SHELL.id())
            {
                if (item1.get_catalog_id(cx)? == ItemId::LILYS_PUMPKIN.id())
                    || (item2.get_catalog_id(cx)? == ItemId::LILYS_PUMPKIN.id())
                {
                    if player.get_skills(cx)?.get_level(cx, skill::cooking(cx)?.id(cx)?)? < 40 {
                        player.message(cx, Some("You need level 40 cooking to do this"))?;
                        return Ok(());
                    }
                    if ifheld_player_i32(cx, player, ItemId::PIE_SHELL.id())?
                        && ifheld_player_i32(cx, player, ItemId::LILYS_PUMPKIN.id())?
                    {
                        if (player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new(cx, ItemId::LILYS_PUMPKIN.id())?))?
                            > ((-1) as i64))
                            && (player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::PIE_SHELL.id())?))?
                                > ((-1) as i64))
                        {
                            give(cx, Some(player), ItemId::UNCOOKED_LILYS_PUMPKIN_PIE.id(), 1)?;
                            mes(cx, &["You add the pumpkin to the pie shell"])?;
                        }
                    }
                }
                // Pumpkin Pie & White Pumpkin Pie
                if (item1.get_catalog_id(cx)? == ItemId::WHITE_PUMPKIN.id())
                    || (item2.get_catalog_id(cx)? == ItemId::WHITE_PUMPKIN.id())
                {
                    if player.get_skills(cx)?.get_level(cx, skill::cooking(cx)?.id(cx)?)? < 80 {
                        player.message(cx, Some("You need level 80 cooking to do this"))?;
                        return Ok(());
                    }
                    if ((player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::EGG.id())?
                        && player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::MILK.id())?)
                        && player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::WHITE_PUMPKIN.id())?)
                        && player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::PIE_SHELL.id())?
                    {
                        if (((player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::EGG.id())?))?
                            > ((-1) as i64))
                            && (player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::MILK.id())?))?
                                > ((-1) as i64)))
                            && (player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::WHITE_PUMPKIN.id())?))?
                                > ((-1) as i64)))
                            && (player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::PIE_SHELL.id())?))?
                                > ((-1) as i64))
                        {
                            let _ = player
                                .get_carried_items(cx)?
                                .get_inventory(cx)?
                                .add(cx, Some(Item::new(cx, ItemId::UNCOOKED_WHITE_PUMPKIN_PIE.id())?))?;
                            player.player_server_message(
                                cx,
                                MessageType::QUEST,
                                Some("You mix the milk, egg, and white pumpkin together into your pie shell"),
                            )?;
                        }
                    } else {
                        if !player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::EGG.id())? {
                            // Egg
                            player.player_server_message(
                                cx,
                                MessageType::QUEST,
                                Some("I also need an egg to make a white pumpkin pie"),
                            )?;
                        } else if !player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::MILK.id())? {
                            // Milk
                            player.player_server_message(
                                cx,
                                MessageType::QUEST,
                                Some("I also need some milk to make a white pumpkin pie"),
                            )?;
                        }
                    }
                    return Ok(());
                }
                if (((((item1.get_catalog_id(cx)? == ItemId::EGG.id())
                    || (item2.get_catalog_id(cx)? == ItemId::EGG.id()))
                    || (item1.get_catalog_id(cx)? == ItemId::MILK.id()))
                    || (item2.get_catalog_id(cx)? == ItemId::MILK.id()))
                    || (item1.get_catalog_id(cx)? == ItemId::PUMPKIN.id()))
                    || (item2.get_catalog_id(cx)? == ItemId::PUMPKIN.id())
                {
                    if player.get_skills(cx)?.get_level(cx, skill::cooking(cx)?.id(cx)?)? < 80 {
                        player.message(cx, Some("You need level 80 cooking to do this"))?;
                        return Ok(());
                    }
                    if ((player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::EGG.id())?
                        && player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::MILK.id())?)
                        && player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::PUMPKIN.id())?)
                        && player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::PIE_SHELL.id())?
                    {
                        if (((player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::EGG.id())?))?
                            > ((-1) as i64))
                            && (player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::MILK.id())?))?
                                > ((-1) as i64)))
                            && (player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::PUMPKIN.id())?))?
                                > ((-1) as i64)))
                            && (player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::PIE_SHELL.id())?))?
                                > ((-1) as i64))
                        {
                            let _ = player
                                .get_carried_items(cx)?
                                .get_inventory(cx)?
                                .add(cx, Some(Item::new(cx, ItemId::UNCOOKED_PUMPKIN_PIE.id())?))?;
                            player.player_server_message(
                                cx,
                                MessageType::QUEST,
                                Some("You mix the milk, egg, and pumpkin together into your pie shell"),
                            )?;
                        }
                    } else {
                        if !player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::EGG.id())? {
                            // Egg
                            player.player_server_message(
                                cx,
                                MessageType::QUEST,
                                Some("I also need an egg to make a pumpkin pie"),
                            )?;
                        } else if !player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::MILK.id())? {
                            // Milk
                            player.player_server_message(
                                cx,
                                MessageType::QUEST,
                                Some("I also need some milk to make a pumpkin pie"),
                            )?;
                        } else if !player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::PUMPKIN.id())? {
                            // Pumpkin
                            if player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::WHITE_PUMPKIN.id())? {
                                if ((player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::EGG.id())?
                                    && player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::MILK.id())?)
                                    && player
                                        .get_carried_items(cx)?
                                        .has_catalog_id_i32(cx, ItemId::WHITE_PUMPKIN.id())?)
                                    && player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::PIE_SHELL.id())?
                                {
                                    if (((player
                                        .get_carried_items(cx)?
                                        .remove(cx, Some(Item::new(cx, ItemId::EGG.id())?))?
                                        > ((-1) as i64))
                                        && (player
                                            .get_carried_items(cx)?
                                            .remove(cx, Some(Item::new(cx, ItemId::MILK.id())?))?
                                            > ((-1) as i64)))
                                        && (player
                                            .get_carried_items(cx)?
                                            .remove(cx, Some(Item::new(cx, ItemId::WHITE_PUMPKIN.id())?))?
                                            > ((-1) as i64)))
                                        && (player
                                            .get_carried_items(cx)?
                                            .remove(cx, Some(Item::new(cx, ItemId::PIE_SHELL.id())?))?
                                            > ((-1) as i64))
                                    {
                                        let _ = player
                                            .get_carried_items(cx)?
                                            .get_inventory(cx)?
                                            .add(cx, Some(Item::new(cx, ItemId::UNCOOKED_WHITE_PUMPKIN_PIE.id())?))?;
                                        player.player_server_message(
                                            cx,
                                            MessageType::QUEST,
                                            Some(
                                                "You mix the milk, egg, and white pumpkin together into your pie shell",
                                            ),
                                        )?;
                                    }
                                }
                            } else {
                                player.player_server_message(
                                    cx,
                                    MessageType::QUEST,
                                    Some("I also need a pumpkin to make a pumpkin pie"),
                                )?;
                            }
                        }
                    }
                }
                return Ok(());
            }
            let mut hm: Option<HarvestingMix> = None;
            for mix in HarvestingMix::values().to_vec() {
                if mix.is_valid(cx, item1.get_catalog_id(cx)?, item2.get_catalog_id(cx)?)? {
                    hm = Some(mix);
                }
            }
            if player.get_carried_items(cx)?.has_catalog_id(cx, nn(&hm)?.d(cx)?.item_id_other.get(), Some(false))? {
                if self.add_harvesting_recipe_cache(cx, player, nn(&hm)?.d(cx)?.item_id_other.get())? {
                    // element added
                    player.message(cx, Some(&nn(&hm)?.d(cx)?.messages.get().get(0)?))?;
                    // Remove secondary ingredient
                    let _ = player
                        .get_carried_items(cx)?
                        .remove(cx, Some(Item::new(cx, nn(&hm)?.d(cx)?.item_id_other.get())?))?;
                } else {
                    // mixture already has enough of that ingredient
                    player.message(cx, Some("Nothing interesting happens"))?;
                }
            }
            Ok(())
        })
    }
}
// Seaweed Soup Mixture
// Giant Carp
// Some edible Seaweed
// Some Garlic
// A potato
// Some Spice
java_enum!(HarvestingMix { CARP_ON_BOWL, SEAWEED_ON_BOWL, GARLIC_ON_BOWL, POTATO_ON_BOWL, SPICE_ON_BOWL });
/// The fields of a constant of `HarvestingMix`.
pub struct HarvestingMixData {
    pub item_id: Field<i32>,
    pub item_id_other: Field<i32>,
    pub messages: Field<Arr<String>>,
}
/// The constants' fields in declaration order, one set per world: made at first use, as the enum's class is initialized.
pub struct HarvestingMixConstants(Vec<Rc<HarvestingMixData>>);
impl Statics for HarvestingMixConstants {
    fn init(cx: &Cx) -> Result<Self> {
        Ok(HarvestingMixConstants(vec![
            HarvestingMix::make(
                cx,
                ItemId::MIXING_BOWL.id(),
                ItemId::GIANT_CARP.id(),
                arr!["you place a tasty carp over the mixing bowl".to_string(),],
            )?,
            HarvestingMix::make(
                cx,
                ItemId::MIXING_BOWL.id(),
                ItemId::EDIBLE_SEAWEED.id(),
                arr!["you put some good seaweed to the mixing bowl".to_string(),],
            )?,
            HarvestingMix::make(
                cx,
                ItemId::MIXING_BOWL.id(),
                ItemId::GARLIC.id(),
                arr!["you add some garlic to the mixture".to_string(),],
            )?,
            HarvestingMix::make(
                cx,
                ItemId::MIXING_BOWL.id(),
                ItemId::POTATO.id(),
                arr!["you put a potato on the mixture".to_string(),],
            )?,
            HarvestingMix::make(
                cx,
                ItemId::MIXING_BOWL.id(),
                ItemId::SPICE.id(),
                arr!["you spice the mixture".to_string(),],
            )?,
        ]))
    }
}
impl HarvestingMix {
    fn make(cx: &Cx, item_one: i32, item_two: i32, messages: Arr<String>) -> Result<Rc<HarvestingMixData>> {
        #[allow(unused_mut)]
        let mut this_item_id: i32 = 0;
        #[allow(unused_mut)]
        let mut this_item_id_other: i32 = 0;
        #[allow(unused_mut)]
        let mut this_messages: Arr<String>;
        this_item_id = item_one;
        this_item_id_other = item_two;
        this_messages = messages.clone();
        Ok(Rc::new(HarvestingMixData {
            item_id: Field::new(this_item_id),
            item_id_other: Field::new(this_item_id_other),
            messages: Field::new(this_messages),
        }))
    }
    /// This constant's fields.
    pub fn d(self, cx: &Cx) -> Result<Rc<HarvestingMixData>> {
        Ok(cx.statics::<HarvestingMixConstants>()?.0[self as usize].clone())
    }
    pub fn is_valid(self, cx: &Cx, i: i32, is: i32) -> Result<bool> {
        return Ok(compare_items_ids(
            cx,
            Item::new(cx, self.d(cx)?.item_id.get())?,
            Item::new(cx, self.d(cx)?.item_id_other.get())?,
            i,
            is,
        )?);
    }
}
