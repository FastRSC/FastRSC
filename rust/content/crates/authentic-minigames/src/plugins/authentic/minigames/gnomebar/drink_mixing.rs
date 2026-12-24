// Translated from fastrsc/content/plugins/authentic/minigames/gnomebar/DrinkMixing.java by tools/content-tools (RustPort); not edited by hand.

use crate::plugins::authentic::minigames::gnomebar::gnome_bartending::GnomeBartending;
use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::compare_items_ids;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifheld;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::reset_gnome_bartending;
use fastrsc_content_api::api::plugins::triggers::use_inv_trigger::UseInvTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct DrinkMixing {
    me: Weak<DrinkMixing>,
    pub gb: Field<Rc<GnomeBartending>>,
}
impl DrinkMixing {
    pub fn new(cx: &Cx) -> Result<Rc<DrinkMixing>> {
        #[allow(unused_mut)]
        let mut this_gb: Rc<GnomeBartending> = GnomeBartending::new(cx)?;
        Ok(Rc::new_cyclic(|me| DrinkMixing { me: me.clone(), gb: Field::new(this_gb) }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<DrinkMixing> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn can_mix(&self, cx: &Cx, item_one: Item, item_two: Item) -> Result<bool> {
        for dm in DrinkMix::values().to_vec() {
            if dm.is_valid(cx, item_one.get_catalog_id(cx)?, item_two.get_catalog_id(cx)?)? {
                return Ok(true);
            }
        }
        return Ok(false);
    }
}
impl UseInvTrigger for DrinkMixing {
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
            let mut dm: Option<DrinkMix> = None;
            for mix in DrinkMix::values().to_vec() {
                if mix.is_valid(cx, item1.get_catalog_id(cx)?, item2.get_catalog_id(cx)?)? {
                    dm = Some(mix);
                }
            }
            if ((player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::FULL_COCKTAIL_GLASS.id(), Some(false))?
                || player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::HALF_COCKTAIL_GLASS.id(), Some(false))?)
                || player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::ODD_LOOKING_COCKTAIL.id(), Some(false))?)
                && (nn(&dm)?.d(cx)?.item_id.get() == ItemId::COCKTAIL_SHAKER.id())
            {
                player.message(cx, Some("you need to finish, drink or drop your unfished cocktail"))?;
                player.message(cx, Some("before you can start another - blurberry's rules"))?;
                return Ok(());
            }
            if player.get_carried_items(cx)?.has_catalog_id(cx, nn(&dm)?.d(cx)?.item_id_other.get(), Some(false))? {
                mes(cx, &[nn(&nn(&dm)?.d(cx)?.messages.get())?.get(0)?.as_str()])?;
                delay(cx, 3).await?;
                // The ingredient or the shaker or glass may be gone by the end of the wait, a deliberate deviation (design §2, U179).
                if (!ifheld(cx, player, nn(&dm)?.d(cx)?.item_id_other.get(), 1)?)
                    || (!ifheld(cx, player, nn(&dm)?.d(cx)?.item_id.get(), 1)?)
                {
                    return Ok(());
                }
                // Remove secondary ingredient
                if nn(&dm)?.d(cx)?.item_id_other.get() == ItemId::MILK.id() {
                    let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::MILK.id())?))?;
                    let _ = player
                        .get_carried_items(cx)?
                        .get_inventory(cx)?
                        .add(cx, Some(Item::new(cx, ItemId::BUCKET.id())?))?;
                } else {
                    let _ = player
                        .get_carried_items(cx)?
                        .remove(cx, Some(Item::new(cx, nn(&dm)?.d(cx)?.item_id_other.get())?))?;
                }
                self.gb.get().add_cocktail_recipe_cache(
                    cx,
                    player,
                    nn(&dm)?.d(cx)?.item_id.get(),
                    nn(&dm)?.d(cx)?.item_id_other.get(),
                )?;
                let mut recipe: String = "".to_string();
                if player.get_cache(cx)?.has_key(cx, Some("cocktail_recipe"))? {
                    recipe = player.get_cache(cx)?.get_string(cx, "cocktail_recipe")?;
                }
                // If complete (denoted with a trailing ! on the recipe)
                if recipe.ends_with("!") {
                    let _ = player
                        .get_carried_items(cx)?
                        .remove(cx, Some(Item::new(cx, nn(&dm)?.d(cx)?.item_id.get())?))?; // Remove base item
                    if self.gb.get().recipe_strings.get().get(self.gb.get().fruit_blast.get())? == recipe.as_str() {
                        give(cx, Some(player), ItemId::FRUIT_BLAST.id(), 1)?;
                    } else if self.gb.get().recipe_strings.get().get(self.gb.get().pineapple_punch.get())?
                        == recipe.as_str()
                    {
                        give(cx, Some(player), ItemId::PINEAPPLE_PUNCH.id(), 1)?;
                    } else if self.gb.get().recipe_strings.get().get(self.gb.get().short_green_guy.get())?
                        == recipe.as_str()
                    {
                        give(cx, Some(player), ItemId::SGG.id(), 1)?;
                    } else if self.gb.get().recipe_strings.get().get(self.gb.get().choc_saturday.get())?
                        == recipe.as_str()
                    {
                        give(cx, Some(player), ItemId::CHOCOLATE_SATURDAY.id(), 1)?;
                    } else if self.gb.get().recipe_strings.get().get(self.gb.get().blurberry_special.get())?
                        == recipe.as_str()
                    {
                        give(cx, Some(player), ItemId::BLURBERRY_SPECIAL.id(), 1)?;
                    } else if self.gb.get().recipe_strings.get().get(self.gb.get().wizard_blizzard.get())?
                        == recipe.as_str()
                    {
                        give(cx, Some(player), ItemId::WIZARD_BLIZZARD.id(), 1)?;
                    }
                    reset_gnome_bartending(cx, player)?;
                } else {
                    let mut some_recipe: bool = false;
                    for chk_recipe in self.gb.get().recipe_strings.get().to_vec() {
                        if chk_recipe.starts_with(recipe.as_str()) {
                            some_recipe = true;
                            break;
                        }
                    }
                    if (nn(&dm)?.d(cx)?.item_id.get() == ItemId::FULL_COCKTAIL_GLASS.id()) && (!some_recipe) {
                        let _ = player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new(cx, nn(&dm)?.d(cx)?.item_id.get())?))?;
                        let _ = player
                            .get_carried_items(cx)?
                            .get_inventory(cx)?
                            .add(cx, Some(Item::new(cx, ItemId::ODD_LOOKING_COCKTAIL.id())?))?;
                        reset_gnome_bartending(cx, player)?;
                    }
                }
                if nn(&nn(&dm)?.d(cx)?.messages.get())?.len() > 1 {
                    player.message(cx, Some(&nn(&nn(&dm)?.d(cx)?.messages.get())?.get(1)?))?;
                }
            }
            Ok(())
        })
    }
}
java_enum!(DrinkMix {
    LEMON_IN_SHAKER,
    ORANGE_IN_SHAKER,
    PINE_APPLE_IN_SHAKER,
    LEMON_SLICES_INTO_DRINK,
    VODKA_IN_SHAKER,
    GIN_IN_SHAKER,
    DWELLBERRIES_IN_SHAKER,
    DICED_PINE_APPLE_INTO_DRINK,
    CREAM_INTO_DRINK,
    LIME_IN_SHAKER,
    LEAVES_INTO_DRINK,
    LIME_SLICES_INTO_DRINK,
    WHISKY_IN_SHAKER,
    MILK_IN_SHAKER,
    LEAVES_IN_SHAKER,
    CHOCOLATE_BAR_INTO_DRINK,
    CHOCOLATE_DUST_INTO_DRINK,
    BRANDY_IN_SHAKER,
    DICED_ORANGE_INTO_DRINK,
    DICED_LEMON_INTO_DRINK,
    DICED_LIME_INTO_DRINK
});
/// The fields of a constant of `DrinkMix`.
pub struct DrinkMixData {
    pub item_id: Field<i32>,
    pub item_id_other: Field<i32>,
    pub messages: Field<Option<Arr<String>>>,
}
/// The constants' fields in declaration order, one set per world: made at first use, as the enum's class is initialized.
pub struct DrinkMixConstants(Vec<Rc<DrinkMixData>>);
impl Statics for DrinkMixConstants {
    fn init(cx: &Cx) -> Result<Self> {
        Ok(DrinkMixConstants(vec![
            DrinkMix::make(
                cx,
                ItemId::COCKTAIL_SHAKER.id(),
                ItemId::LEMON.id(),
                arr![
                    "you squeeze the juice from the lemon...".to_string(),
                    "....into your cocktail shaker and shake well".to_string(),
                ],
            )?,
            DrinkMix::make(
                cx,
                ItemId::COCKTAIL_SHAKER.id(),
                ItemId::ORANGE.id(),
                arr![
                    "you squeeze the juice from the orange...".to_string(),
                    "....into your cocktail shaker and shake well".to_string(),
                ],
            )?,
            DrinkMix::make(
                cx,
                ItemId::COCKTAIL_SHAKER.id(),
                ItemId::FRESH_PINEAPPLE.id(),
                arr![
                    "you squeeze the juice from the pineapple...".to_string(),
                    "....into your cocktail shaker and shake well".to_string(),
                ],
            )?,
            DrinkMix::make(
                cx,
                ItemId::FULL_COCKTAIL_GLASS.id(),
                ItemId::LEMON_SLICES.id(),
                arr!["you place the lemon slices on the edge of the glass".to_string(),],
            )?,
            DrinkMix::make(
                cx,
                ItemId::COCKTAIL_SHAKER.id(),
                ItemId::VODKA.id(),
                arr!["you pour the vodka into the cocktail shaker".to_string(), "you shake the container".to_string(),],
            )?,
            DrinkMix::make(
                cx,
                ItemId::COCKTAIL_SHAKER.id(),
                ItemId::GIN.id(),
                arr!["you pour the gin into the cocktail shaker".to_string(), "you shake the container".to_string(),],
            )?,
            DrinkMix::make(
                cx,
                ItemId::COCKTAIL_SHAKER.id(),
                ItemId::DWELLBERRIES.id(),
                arr![
                    "you squeeze the juice from the dwellberries...".to_string(),
                    "....into your cocktail shaker and shake well".to_string(),
                ],
            )?,
            DrinkMix::make(
                cx,
                ItemId::FULL_COCKTAIL_GLASS.id(),
                ItemId::PINEAPPLE_CHUNKS.id(),
                arr!["you add the pineapple chunks to the drink".to_string(),],
            )?,
            DrinkMix::make(
                cx,
                ItemId::FULL_COCKTAIL_GLASS.id(),
                ItemId::CREAM.id(),
                arr!["you pour the thick cream into the drink".to_string(),],
            )?,
            DrinkMix::make(
                cx,
                ItemId::COCKTAIL_SHAKER.id(),
                ItemId::LIME.id(),
                arr![
                    "you squeeze the juice from the lime...".to_string(),
                    "....into your cocktail shaker and shake well".to_string(),
                ],
            )?,
            DrinkMix::make(
                cx,
                ItemId::FULL_COCKTAIL_GLASS.id(),
                ItemId::EQUA_LEAVES.id(),
                arr!["you sprinkle the leaves over the drink".to_string(),],
            )?,
            DrinkMix::make(
                cx,
                ItemId::FULL_COCKTAIL_GLASS.id(),
                ItemId::LIME_SLICES.id(),
                arr!["you place the lime slices on the edge of the glass".to_string(),],
            )?,
            DrinkMix::make(
                cx,
                ItemId::COCKTAIL_SHAKER.id(),
                ItemId::WHISKY.id(),
                arr!["you pour the whisky into the cocktail shaker".to_string(), "you shake the container".to_string(),],
            )?,
            DrinkMix::make(
                cx,
                ItemId::COCKTAIL_SHAKER.id(),
                ItemId::MILK.id(),
                arr!["you pour the milk into the cocktail shaker".to_string(), "and shake thoroughly".to_string(),],
            )?,
            DrinkMix::make(
                cx,
                ItemId::COCKTAIL_SHAKER.id(),
                ItemId::EQUA_LEAVES.id(),
                arr!["you sprinkle the equa leaves into the shaker".to_string(), "and shake thoroughly".to_string(),],
            )?,
            DrinkMix::make(
                cx,
                ItemId::FULL_COCKTAIL_GLASS.id(),
                ItemId::CHOCOLATE_BAR.id(),
                arr!["you crumble the chocolate into the drink".to_string(),],
            )?,
            DrinkMix::make(
                cx,
                ItemId::FULL_COCKTAIL_GLASS.id(),
                ItemId::CHOCOLATE_DUST.id(),
                arr!["you sprinkle the chocolate dust over the drink".to_string(),],
            )?,
            DrinkMix::make(
                cx,
                ItemId::COCKTAIL_SHAKER.id(),
                ItemId::BRANDY.id(),
                arr!["you pour the brandy into the cocktail shaker".to_string(), "you shake the container".to_string(),],
            )?,
            DrinkMix::make(
                cx,
                ItemId::FULL_COCKTAIL_GLASS.id(),
                ItemId::DICED_ORANGE.id(),
                arr!["you add the diced orange to the drink".to_string(),],
            )?,
            DrinkMix::make(
                cx,
                ItemId::FULL_COCKTAIL_GLASS.id(),
                ItemId::DICED_LEMON.id(),
                arr!["you add the diced lemon to the drink".to_string(),],
            )?,
            DrinkMix::make(
                cx,
                ItemId::FULL_COCKTAIL_GLASS.id(),
                ItemId::LIME_CHUNKS.id(),
                arr!["you add the lime chunks to the drink".to_string(),],
            )?,
        ]))
    }
}
impl DrinkMix {
    fn make(cx: &Cx, item_one: i32, item_two: i32, messages: Arr<String>) -> Result<Rc<DrinkMixData>> {
        #[allow(unused_mut)]
        let mut this_item_id: i32 = 0;
        #[allow(unused_mut)]
        let mut this_item_id_other: i32 = 0;
        #[allow(unused_mut)]
        let mut this_messages: Option<Arr<String>> = None;
        this_item_id = item_one;
        this_item_id_other = item_two;
        this_messages = Some(messages.clone());
        Ok(Rc::new(DrinkMixData {
            item_id: Field::new(this_item_id),
            item_id_other: Field::new(this_item_id_other),
            messages: Field::new(this_messages),
        }))
    }
    /// This constant's fields.
    pub fn d(self, cx: &Cx) -> Result<Rc<DrinkMixData>> {
        Ok(cx.statics::<DrinkMixConstants>()?.0[self as usize].clone())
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
