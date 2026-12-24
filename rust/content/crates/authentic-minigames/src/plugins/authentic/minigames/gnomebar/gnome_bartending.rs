// Translated from fastrsc/content/plugins/authentic/minigames/gnomebar/GnomeBartending.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::in_array_object_objects;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::reset_gnome_bartending;
use fastrsc_content_api::api::plugins::triggers::op_inv_trigger::OpInvTrigger;
use fastrsc_content_api::api::plugins::triggers::use_loc_trigger::UseLocTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_java::format::Arg;

pub struct GnomeBartending {
    me: Weak<GnomeBartending>,
    pub fruit_blast: Field<i32>,
    pub pineapple_punch: Field<i32>,
    pub drunk_dragon: Field<i32>,
    pub short_green_guy: Field<i32>,
    pub choc_saturday: Field<i32>,
    pub blurberry_special: Field<i32>,
    pub wizard_blizzard: Field<i32>,
    pub recipe_strings: Field<Arr<String>>,
}
impl GnomeBartending {
    pub fn new(cx: &Cx) -> Result<Rc<GnomeBartending>> {
        #[allow(unused_mut)]
        let mut this_fruit_blast: i32 = 0;
        #[allow(unused_mut)]
        let mut this_pineapple_punch: i32 = 1;
        #[allow(unused_mut)]
        let mut this_drunk_dragon: i32 = 2;
        #[allow(unused_mut)]
        let mut this_short_green_guy: i32 = 3;
        #[allow(unused_mut)]
        let mut this_choc_saturday: i32 = 4;
        #[allow(unused_mut)]
        let mut this_blurberry_special: i32 = 5;
        #[allow(unused_mut)]
        let mut this_wizard_blizzard: i32 = 6;
        #[allow(unused_mut)]
        let mut this_recipe_strings: Arr<String> = arr![
            text::format(
                "%d%d-%d%d-%d%d-%d-%d%d!",
                &[
                    Arg::Int(ItemId::LEMON.id()),
                    Arg::Int(ItemId::COCKTAIL_SHAKER.id()),
                    Arg::Int(ItemId::ORANGE.id()),
                    Arg::Int(ItemId::COCKTAIL_SHAKER.id()),
                    Arg::Int(ItemId::FRESH_PINEAPPLE.id()),
                    Arg::Int(ItemId::COCKTAIL_SHAKER.id()),
                    Arg::Int(ItemId::COCKTAIL_SHAKER.id()),
                    Arg::Int(ItemId::LEMON_SLICES.id()),
                    Arg::Int(ItemId::FULL_COCKTAIL_GLASS.id()),
                ]
            )?,
            text::format(
                "%d%d-%d%d-%d%d-%d%d-%d-%d%d-%d%d-%d%d!",
                &[
                    Arg::Int(ItemId::FRESH_PINEAPPLE.id()),
                    Arg::Int(ItemId::COCKTAIL_SHAKER.id()),
                    Arg::Int(ItemId::FRESH_PINEAPPLE.id()),
                    Arg::Int(ItemId::COCKTAIL_SHAKER.id()),
                    Arg::Int(ItemId::LEMON.id()),
                    Arg::Int(ItemId::COCKTAIL_SHAKER.id()),
                    Arg::Int(ItemId::ORANGE.id()),
                    Arg::Int(ItemId::COCKTAIL_SHAKER.id()),
                    Arg::Int(ItemId::COCKTAIL_SHAKER.id()),
                    Arg::Int(ItemId::PINEAPPLE_CHUNKS.id()),
                    Arg::Int(ItemId::FULL_COCKTAIL_GLASS.id()),
                    Arg::Int(ItemId::LIME_CHUNKS.id()),
                    Arg::Int(ItemId::FULL_COCKTAIL_GLASS.id()),
                    Arg::Int(ItemId::LIME_SLICES.id()),
                    Arg::Int(ItemId::FULL_COCKTAIL_GLASS.id()),
                ]
            )?,
            text::format(
                "%d%d-%d%d-%d%d-%d-%d%d-%d%d-%d!",
                &[
                    Arg::Int(ItemId::VODKA.id()),
                    Arg::Int(ItemId::COCKTAIL_SHAKER.id()),
                    Arg::Int(ItemId::GIN.id()),
                    Arg::Int(ItemId::COCKTAIL_SHAKER.id()),
                    Arg::Int(ItemId::DWELLBERRIES.id()),
                    Arg::Int(ItemId::COCKTAIL_SHAKER.id()),
                    Arg::Int(ItemId::COCKTAIL_SHAKER.id()),
                    Arg::Int(ItemId::PINEAPPLE_CHUNKS.id()),
                    Arg::Int(ItemId::FULL_COCKTAIL_GLASS.id()),
                    Arg::Int(ItemId::CREAM.id()),
                    Arg::Int(ItemId::FULL_COCKTAIL_GLASS.id()),
                    Arg::Int(ItemId::FULL_COCKTAIL_GLASS.id()),
                ]
            )?,
            text::format(
                "%d%d-%d%d-%d%d-%d%d-%d-%d%d-%d%d!",
                &[
                    Arg::Int(ItemId::VODKA.id()),
                    Arg::Int(ItemId::COCKTAIL_SHAKER.id()),
                    Arg::Int(ItemId::LIME.id()),
                    Arg::Int(ItemId::COCKTAIL_SHAKER.id()),
                    Arg::Int(ItemId::LIME.id()),
                    Arg::Int(ItemId::COCKTAIL_SHAKER.id()),
                    Arg::Int(ItemId::LIME.id()),
                    Arg::Int(ItemId::COCKTAIL_SHAKER.id()),
                    Arg::Int(ItemId::COCKTAIL_SHAKER.id()),
                    Arg::Int(ItemId::EQUA_LEAVES.id()),
                    Arg::Int(ItemId::FULL_COCKTAIL_GLASS.id()),
                    Arg::Int(ItemId::LIME_SLICES.id()),
                    Arg::Int(ItemId::FULL_COCKTAIL_GLASS.id()),
                ]
            )?,
            text::format(
                "%d%d-%d%d-%d%d-%d-%d%d-%d-%d%d-%d%d!",
                &[
                    Arg::Int(ItemId::WHISKY.id()),
                    Arg::Int(ItemId::COCKTAIL_SHAKER.id()),
                    Arg::Int(ItemId::MILK.id()),
                    Arg::Int(ItemId::COCKTAIL_SHAKER.id()),
                    Arg::Int(ItemId::EQUA_LEAVES.id()),
                    Arg::Int(ItemId::COCKTAIL_SHAKER.id()),
                    Arg::Int(ItemId::COCKTAIL_SHAKER.id()),
                    Arg::Int(ItemId::CHOCOLATE_BAR.id()),
                    Arg::Int(ItemId::FULL_COCKTAIL_GLASS.id()),
                    Arg::Int(ItemId::FULL_COCKTAIL_GLASS.id()),
                    Arg::Int(ItemId::CREAM.id()),
                    Arg::Int(ItemId::FULL_COCKTAIL_GLASS.id()),
                    Arg::Int(ItemId::CHOCOLATE_DUST.id()),
                    Arg::Int(ItemId::FULL_COCKTAIL_GLASS.id()),
                ]
            )?,
            text::format(
                "%d%d-%d%d-%d%d-%d%d-%d%d-%d%d-%d-%d%d-%d%d-%d%d-%d%d!",
                &[
                    Arg::Int(ItemId::VODKA.id()),
                    Arg::Int(ItemId::COCKTAIL_SHAKER.id()),
                    Arg::Int(ItemId::GIN.id()),
                    Arg::Int(ItemId::COCKTAIL_SHAKER.id()),
                    Arg::Int(ItemId::BRANDY.id()),
                    Arg::Int(ItemId::COCKTAIL_SHAKER.id()),
                    Arg::Int(ItemId::LEMON.id()),
                    Arg::Int(ItemId::COCKTAIL_SHAKER.id()),
                    Arg::Int(ItemId::LEMON.id()),
                    Arg::Int(ItemId::COCKTAIL_SHAKER.id()),
                    Arg::Int(ItemId::ORANGE.id()),
                    Arg::Int(ItemId::COCKTAIL_SHAKER.id()),
                    Arg::Int(ItemId::COCKTAIL_SHAKER.id()),
                    Arg::Int(ItemId::DICED_ORANGE.id()),
                    Arg::Int(ItemId::FULL_COCKTAIL_GLASS.id()),
                    Arg::Int(ItemId::DICED_LEMON.id()),
                    Arg::Int(ItemId::FULL_COCKTAIL_GLASS.id()),
                    Arg::Int(ItemId::LIME_SLICES.id()),
                    Arg::Int(ItemId::FULL_COCKTAIL_GLASS.id()),
                    Arg::Int(ItemId::EQUA_LEAVES.id()),
                    Arg::Int(ItemId::FULL_COCKTAIL_GLASS.id()),
                ]
            )?,
            text::format(
                "%d%d-%d%d-%d%d-%d%d-%d%d-%d%d-%d%d-%d-%d%d-%d%d!",
                &[
                    Arg::Int(ItemId::FRESH_PINEAPPLE.id()),
                    Arg::Int(ItemId::COCKTAIL_SHAKER.id()),
                    Arg::Int(ItemId::ORANGE.id()),
                    Arg::Int(ItemId::COCKTAIL_SHAKER.id()),
                    Arg::Int(ItemId::LEMON.id()),
                    Arg::Int(ItemId::COCKTAIL_SHAKER.id()),
                    Arg::Int(ItemId::LIME.id()),
                    Arg::Int(ItemId::COCKTAIL_SHAKER.id()),
                    Arg::Int(ItemId::VODKA.id()),
                    Arg::Int(ItemId::COCKTAIL_SHAKER.id()),
                    Arg::Int(ItemId::VODKA.id()),
                    Arg::Int(ItemId::COCKTAIL_SHAKER.id()),
                    Arg::Int(ItemId::GIN.id()),
                    Arg::Int(ItemId::COCKTAIL_SHAKER.id()),
                    Arg::Int(ItemId::COCKTAIL_SHAKER.id()),
                    Arg::Int(ItemId::PINEAPPLE_CHUNKS.id()),
                    Arg::Int(ItemId::FULL_COCKTAIL_GLASS.id()),
                    Arg::Int(ItemId::LIME_SLICES.id()),
                    Arg::Int(ItemId::FULL_COCKTAIL_GLASS.id()),
                ]
            )?,
        ];
        Ok(Rc::new_cyclic(|me| GnomeBartending {
            me: me.clone(),
            fruit_blast: Field::new(this_fruit_blast),
            pineapple_punch: Field::new(this_pineapple_punch),
            drunk_dragon: Field::new(this_drunk_dragon),
            short_green_guy: Field::new(this_short_green_guy),
            choc_saturday: Field::new(this_choc_saturday),
            blurberry_special: Field::new(this_blurberry_special),
            wizard_blizzard: Field::new(this_wizard_blizzard),
            recipe_strings: Field::new(this_recipe_strings),
        }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<GnomeBartending> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn can_heat(&self, cx: &Cx, item: Item, object: GameObject) -> Result<bool> {
        if (((item.get_catalog_id(cx)? == ItemId::FULL_COCKTAIL_GLASS.id())
            || (item.get_catalog_id(cx)? == ItemId::HALF_COCKTAIL_GLASS.id()))
            || (item.get_catalog_id(cx)? == ItemId::ODD_LOOKING_COCKTAIL.id()))
            && in_array_object_objects(cx, Obj::from(object.get_id(cx)?), &[Obj::from(119)])?
        {
            return Ok(true);
        }
        return Ok(false);
    }
    pub async fn handle_cocktail_heating(&self, cx: &Cx, item: Item, player: Player, object: GameObject) -> Result<()> {
        mes(cx, &["you briefly place the drink in the oven"])?;
        delay(cx, 3).await?;
        player.message(cx, Some("you remove the warm drink"))?;
        if item.get_catalog_id(cx)? == ItemId::FULL_COCKTAIL_GLASS.id() {
            let recipe_success: bool = self.add_cocktail_recipe_cache(cx, player, -1, item.get_catalog_id(cx)?)?; //heat the drink
            if recipe_success {
                // Drunk Dragon
                if player.get_cache(cx)?.get_string(cx, "cocktail_recipe")?
                    == self.recipe_strings.get().get(self.drunk_dragon.get())?.as_str()
                {
                    // The glass may be gone by the end of the heating, a deliberate deviation (design §2, U179).
                    if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, item.get_catalog_id(cx)?)?))?
                        == ((-1) as i64)
                    {
                        return Ok(());
                    }
                    give(cx, Some(player), ItemId::DRUNK_DRAGON.id(), 1)?;
                    reset_gnome_bartending(cx, player)?;
                }
            } else {
                // The glass may be gone by the end of the heating, a deliberate deviation (design §2, U179).
                if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, item.get_catalog_id(cx)?)?))?
                    == ((-1) as i64)
                {
                    return Ok(());
                }
                let _ = player
                    .get_carried_items(cx)?
                    .get_inventory(cx)?
                    .add(cx, Some(Item::new(cx, ItemId::ODD_LOOKING_COCKTAIL.id())?))?;
                reset_gnome_bartending(cx, player)?;
            }
        }
        Ok(())
    }
    pub async fn pour_glass(&self, cx: &Cx, item: Item, player: Player) -> Result<()> {
        if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::COCKTAIL_GLASS.id(), Some(false))? {
            let mut recipe: String = "".to_string();
            if player.get_cache(cx)?.has_key(cx, Some("cocktail_recipe"))? {
                recipe = player.get_cache(cx)?.get_string(cx, "cocktail_recipe")?;
            }
            if (!recipe.is_empty()) && (!recipe.contains(format!("-{}", ItemId::COCKTAIL_SHAKER.id()).as_str())) {
                let mut full: bool = false;
                for chk_recipe in self.recipe_strings.get().to_vec() {
                    if chk_recipe.starts_with(format!("{}-{}", recipe, ItemId::COCKTAIL_SHAKER.id()).as_str()) {
                        full = true;
                        break;
                    }
                }
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::COCKTAIL_GLASS.id())?))?;
                if full {
                    let _ = player
                        .get_carried_items(cx)?
                        .get_inventory(cx)?
                        .add(cx, Some(Item::new(cx, ItemId::FULL_COCKTAIL_GLASS.id())?))?;
                } else {
                    let _ = player
                        .get_carried_items(cx)?
                        .get_inventory(cx)?
                        .add(cx, Some(Item::new(cx, ItemId::HALF_COCKTAIL_GLASS.id())?))?;
                }
                self.add_cocktail_recipe_cache(cx, player, -1, item.get_catalog_id(cx)?)?;
                mes(cx, &["you pour the contents into a glass"])?;
            } else {
                mes(cx, &["you need to put some contents into the shaker"])?;
            }
            delay_none(cx).await?;
        } else {
            player.message(cx, Some("first you'll need a glass to pour the drink into"))?;
        }
        Ok(())
    }
    pub fn add_cocktail_recipe_cache(&self, cx: &Cx, player: Player, base_id: i32, action_id: i32) -> Result<bool> {
        let mut recipe_string: String = "".to_string();
        // Get a stored recipe if one exists
        if player.get_cache(cx)?.has_key(cx, Some("cocktail_recipe"))? {
            recipe_string = format!("{}-", player.get_cache(cx)?.get_string(cx, "cocktail_recipe")?);
        }
        // Base ID is -1 for pouring and heating AKA an empty string.
        let mut base_id_string: String = "".to_string();
        if base_id == (-1) {
            base_id_string = format!("{}", action_id);
        } else {
            base_id_string = format!("{}{}", action_id, base_id);
        }
        recipe_string = format!("{}{}", recipe_string.clone(), base_id_string);
        // Check recipe against cocktail guide to ensure we are still following a recipe and not starting a new one.
        let mut alternate_recipestring: String = "".to_string();
        for recipe in self.recipe_strings.get().to_vec() {
            // Completed
            if recipe == format!("{}!", recipe_string).as_str() {
                player.get_cache(cx)?.store_str_str(
                    cx,
                    Some("cocktail_recipe"),
                    Some(&format!("{}!", recipe_string)),
                )?;
                return Ok(true);
            }
            // Partially complete
            if recipe.starts_with(recipe_string.as_str()) {
                player.get_cache(cx)?.store_str_str(cx, Some("cocktail_recipe"), Some(&recipe_string))?;
                return Ok(true);
            }
            if (alternate_recipestring == "") && recipe.starts_with(base_id_string.as_str()) {
                alternate_recipestring = base_id_string.clone();
            }
        }
        player.get_cache(cx)?.store_str_str(cx, Some("cocktail_recipe"), Some(&base_id_string))?;
        return Ok(false);
    }
}
impl OpInvTrigger for GnomeBartending {
    fn on_op_inv<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item: Item,
        command: String,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if item.get_catalog_id(cx)? == ItemId::COCKTAIL_SHAKER.id() {
                self.pour_glass(cx, item, player).await?;
            }
            Ok(())
        })
    }
    fn block_op_inv(&self, cx: &Cx, player: Player, inv_index: i32, item: Item, command: String) -> Result<bool> {
        return Ok(item.get_catalog_id(cx)? == ItemId::COCKTAIL_SHAKER.id());
    }
}
impl UseLocTrigger for GnomeBartending {
    fn block_use_loc(&self, cx: &Cx, player: Player, obj: GameObject, item: Item) -> Result<bool> {
        return Ok(self.can_heat(cx, item, obj)?);
    }
    fn on_use_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            self.handle_cocktail_heating(cx, item, player, obj).await?;
            Ok(())
        })
    }
}
// 0 Fruit Blast
// Step One: Lemon on Cocktail Shaker
// Step Two: Orange on Cocktail Shaker
// Step Three: Pineapple on Cocktail Shaker
// Step Four: Pour into glass
// Step Five: Lemon slices on glass
// 1 Pineapple Punch
// Step One: Pineapple on Cocktail Shaker
// Step Two: Pineapple on Cocktail Shaker
// Step Three: Lemon on Cocktail Shaker
// Step Four: Orange on Cocktail Shaker
// Step Five: Pour into glass
// Step Six: Pineapple chunks on glass
// Step Seven: Lime chunks on glass
// Step Eight: Lime slices on glass
// 2 Drunk Dragon
// Step One: Vodka on Cocktail Shaker
// Step Two: Gin on Cocktail Shaker
// Step Three: Dwellberries on Cocktail Shaker
// Step Four: Pour into glass
// Step Five: Pineapple chunks on glass
// Step Six: Cream on glass
// Step Seven: Heat drink
// 3 Short Green Guy (SGG)
// Step One: Vodka on Cocktail Shaker
// Step Two: Lime on Cocktail Shaker
// Step Three: Lime on Cocktail Shaker
// Step Four: Lime on Cocktail Shaker
// Step Five: Pour into glass
// Step Six: Equa leaves on glass
// Step Seven: Lime slices on glass
// 4 Choc Saturday
// Step One: Whisky on Cocktail Shaker
// Step Two: Milk on Cocktail Shaker
// Step Three: Equa leaves on Cocktail Shaker
// Step Four: Pour into glass
// Step Five: Chocolate on glass
// Step Six: Heat drink
// Step Seven: Cream on glass
// Step Eight: Chocolate dust on glass
// 5 Blurberry Special
// Step One: Vodka on Cocktail Shaker
// Step Two: Gin on Cocktail Shaker
// Step Three: Brandy on Cocktail Shaker
// Step Four: Lemon on Cocktail Shaker
// Step Five: Lemon on Cocktail Shaker
// Step Six: Orange on Cocktail Shaker
// Step Seven: Pour into glass
// Step Eight: Orange chunks on glass
// Step Nine: Lemon chunks on glass
// Step Ten: Lime slices on glass
// Step Eleven: Equa leaves on glass
// 6 Wizard Blizzard
// Step One: Pineapple on Cocktail Shaker
// Step Two: Orange on Cocktail Shaker
// Step Three: Lemon on Cocktail Shaker
// Step Four: Lime on Cocktail Shaker
// Step Five: Vodka on Cocktail Shaker
// Step Six: Vodka on Cocktail Shaker
// Step Seven: Gin on Cocktail Shaker
// Step Eight: Pour into glass
// Step Nine: Pineapple chunks on glass
// Step Ten: Lime slices on glass
