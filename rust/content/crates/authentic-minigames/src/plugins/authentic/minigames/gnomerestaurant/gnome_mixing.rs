// Translated from fastrsc/content/plugins/authentic/minigames/gnomerestaurant/GnomeMixing.java by tools/content-tools (RustPort); not edited by hand.

use crate::plugins::authentic::minigames::gnomerestaurant::gnome_cooking::GnomeCooking;
use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::compare_items_ids;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::reset_gnome_cooking;
use fastrsc_content_api::api::plugins::triggers::use_inv_trigger::UseInvTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct GnomeMixing {
    me: Weak<GnomeMixing>,
    pub gc: Field<Rc<GnomeCooking>>,
}
impl GnomeMixing {
    pub fn new(cx: &Cx) -> Result<Rc<GnomeMixing>> {
        #[allow(unused_mut)]
        let mut this_gc: Rc<GnomeCooking> = GnomeCooking::new(cx)?;
        Ok(Rc::new_cyclic(|me| GnomeMixing { me: me.clone(), gc: Field::new(this_gc) }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<GnomeMixing> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn can_mix(&self, cx: &Cx, item_one: Item, item_two: Item) -> Result<bool> {
        for gm in GnomeMix::values().to_vec() {
            if gm.is_valid(cx, item_one.get_catalog_id(cx)?, item_two.get_catalog_id(cx)?)? {
                return Ok(true);
            }
        }
        return Ok(false);
    }
}
impl UseInvTrigger for GnomeMixing {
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
            let mut gm: Option<GnomeMix> = None;
            for mix in GnomeMix::values().to_vec() {
                if mix.is_valid(cx, item1.get_catalog_id(cx)?, item2.get_catalog_id(cx)?)? {
                    gm = Some(mix);
                }
            }
            if player.get_carried_items(cx)?.has_catalog_id(cx, nn(&gm)?.d(cx)?.item_id_other.get(), Some(false))? {
                // Remove secondary ingredient
                if nn(&gm)?.d(cx)?.item_id_other.get() != ItemId::GNOME_SPICE.id() {
                    let _ = player
                        .get_carried_items(cx)?
                        .remove(cx, Some(Item::new(cx, nn(&gm)?.d(cx)?.item_id_other.get())?))?;
                }
                self.gc.get().add_gnome_recipe_cache(
                    cx,
                    player,
                    nn(&gm)?.d(cx)?.item_id.get(),
                    nn(&gm)?.d(cx)?.item_id_other.get(),
                )?;
                let mut recipe: String = "".to_string();
                if player.get_cache(cx)?.has_key(cx, Some("gnome_recipe"))? {
                    recipe = player.get_cache(cx)?.get_string(cx, "gnome_recipe")?;
                }
                // If complete (denoted with a trailing ! on the recipe)
                if recipe.ends_with("!") {
                    // The trigger's item is still carried at the plugin's first run (design §2, U178).
                    let _ = player
                        .get_carried_items(cx)?
                        .remove(cx, Some(Item::new(cx, nn(&gm)?.d(cx)?.item_id.get())?))?; // Remove base item
                    if self.gc.get().recipe_strings.get().get(self.gc.get().choc_crunchie.get())? == recipe.as_str() {
                        give(cx, Some(player), ItemId::CHOC_CRUNCHIES.id(), 1)?;
                    } else if self.gc.get().recipe_strings.get().get(self.gc.get().worm_crunchie.get())?
                        == recipe.as_str()
                    {
                        give(cx, Some(player), ItemId::WORM_CRUNCHIES.id(), 1)?;
                    } else if self.gc.get().recipe_strings.get().get(self.gc.get().toad_crunchie.get())?
                        == recipe.as_str()
                    {
                        give(cx, Some(player), ItemId::TOAD_CRUNCHIES.id(), 1)?;
                    } else if self.gc.get().recipe_strings.get().get(self.gc.get().spicy_crunchie.get())?
                        == recipe.as_str()
                    {
                        give(cx, Some(player), ItemId::SPICE_CRUNCHIES.id(), 1)?;
                    } else if self.gc.get().recipe_strings.get().get(self.gc.get().cheese_and_tomato_batta.get())?
                        == recipe.as_str()
                    {
                        give(cx, Some(player), ItemId::CHEESE_AND_TOMATO_BATTA.id(), 1)?;
                    } else if self.gc.get().recipe_strings.get().get(self.gc.get().worm_batta.get())? == recipe.as_str()
                    {
                        give(cx, Some(player), ItemId::WORM_BATTA.id(), 1)?;
                    } else if self.gc.get().recipe_strings.get().get(self.gc.get().fruit_batta.get())?
                        == recipe.as_str()
                    {
                        give(cx, Some(player), ItemId::FRUIT_BATTA.id(), 1)?;
                    } else if self.gc.get().recipe_strings.get().get(self.gc.get().veg_batta.get())? == recipe.as_str()
                    {
                        give(cx, Some(player), ItemId::VEG_BATTA.id(), 1)?;
                    } else if self.gc.get().recipe_strings.get().get(self.gc.get().choc_bomb.get())? == recipe.as_str()
                    {
                        give(cx, Some(player), ItemId::CHOCOLATE_BOMB.id(), 1)?;
                    } else if self.gc.get().recipe_strings.get().get(self.gc.get().vegball.get())? == recipe.as_str() {
                        give(cx, Some(player), ItemId::VEGBALL.id(), 1)?;
                    } else if self.gc.get().recipe_strings.get().get(self.gc.get().worm_hole.get())? == recipe.as_str()
                    {
                        give(cx, Some(player), ItemId::WORM_HOLE.id(), 1)?;
                    }
                    reset_gnome_cooking(cx, player)?;
                }
                player.message(cx, Some(&nn(&nn(&gm)?.d(cx)?.messages.get())?.get(0)?))?;
            }
            Ok(())
        })
    }
}
java_enum!(GnomeMix {
    CHEESE_ON_BATTA,
    TOMATO_ON_BATTA,
    SPRINKLE_LEAVE_ON_BATTA,
    CHOCOLATE_ON_BOWL,
    LEAVES_ON_BOWL,
    CREAM_ON_BOWL,
    SPRINKLE_CHOCO_DUST_ON_BOWL,
    AQUA_LEAVES_ON_TOADLEGS,
    SPRINKLE_SPICE_ON_TOADLEGS,
    SEASONED_TOADLEGS_ON_BATTA,
    KINGWORMS_ON_BOWL,
    ONIONS_ON_BOWL,
    GNOMESPICE_ON_BOWL,
    SPRINKLE_SPICE_ON_DOUGH,
    TOADLEGS_ON_DOUGH,
    SPRINKLE_LEAVE_ON_CRUNCHIES,
    GNOMESPICE_ON_WORM,
    KINGWORM_ON_BATTA,
    ONION_ON_BATTA,
    CABBAGE_ON_BATTA,
    DWELLBERRIES_ON_BATTA,
    COCOLATE_ON_DOUGH,
    CHOCO_DUST_ON_CRUNCHIES,
    POTATOES_ON_BOWL,
    TOADLEGS_ON_BOWL,
    ADD_CHEESE_TO_BOWL,
    DWELLBERRIES_ON_BOWL,
    LEAVES_ON_DOUGH,
    KINGWORMS_ON_DOUGH,
    SPRINKLE_SPICE_OVER_CRUNCHIES,
    DICED_ORANGE_ON_BATTA,
    LIME_ON_BATTA,
    PINE_APPLE_ON_BATTA,
    SPRINKLE_SPICE_OVER_BATTA
});
/// The fields of a constant of `GnomeMix`.
pub struct GnomeMixData {
    pub item_id: Field<i32>,
    pub item_id_other: Field<i32>,
    pub messages: Field<Option<Arr<String>>>,
}
/// The constants' fields in declaration order, one set per world: made at first use, as the enum's class is initialized.
pub struct GnomeMixConstants(Vec<Rc<GnomeMixData>>);
impl Statics for GnomeMixConstants {
    fn init(cx: &Cx) -> Result<Self> {
        Ok(GnomeMixConstants(vec![
            GnomeMix::make(
                cx,
                ItemId::GNOMEBATTA.id(),
                ItemId::CHEESE.id(),
                arr!["you crumble the cheese over the gnome batta".to_string(),],
            )?,
            GnomeMix::make(
                cx,
                ItemId::GNOMEBATTA.id(),
                ItemId::TOMATO.id(),
                arr!["you add the tomato to the gnome batta".to_string(),],
            )?,
            GnomeMix::make(
                cx,
                ItemId::GNOMEBATTA.id(),
                ItemId::EQUA_LEAVES.id(),
                arr!["you sprinkle the equa leaves over the gnome batta".to_string(),],
            )?,
            GnomeMix::make(
                cx,
                ItemId::GNOMEBOWL.id(),
                ItemId::CHOCOLATE_BAR.id(),
                arr!["you add the chocolate to the dough bowl".to_string(),],
            )?,
            GnomeMix::make(
                cx,
                ItemId::GNOMEBOWL.id(),
                ItemId::EQUA_LEAVES.id(),
                arr!["you add the equa leaves to the dough bowl".to_string(),],
            )?,
            GnomeMix::make(
                cx,
                ItemId::GNOMEBOWL.id(),
                ItemId::CREAM.id(),
                arr!["you pour thick cream over the gnome bowl".to_string(),],
            )?,
            GnomeMix::make(
                cx,
                ItemId::GNOMEBOWL.id(),
                ItemId::CHOCOLATE_DUST.id(),
                arr!["you sprinkle the chocolate dust over the gnome bowl".to_string(),],
            )?,
            GnomeMix::make(
                cx,
                ItemId::TOAD_LEGS.id(),
                ItemId::EQUA_LEAVES.id(),
                arr!["you mix the equa leaves with your toads legs".to_string(),],
            )?,
            GnomeMix::make(
                cx,
                ItemId::TOAD_LEGS.id(),
                ItemId::GNOME_SPICE.id(),
                arr!["you sprinkle the spice over the toads legs".to_string(),],
            )?,
            GnomeMix::make(
                cx,
                ItemId::GNOMEBATTA.id(),
                ItemId::TOAD_LEGS.id(),
                arr!["you add the toads legs to the gnome batta".to_string(),],
            )?,
            GnomeMix::make(
                cx,
                ItemId::GNOMEBOWL.id(),
                ItemId::KING_WORM.id(),
                arr!["you add the worm to the dough bowl".to_string(),],
            )?,
            GnomeMix::make(
                cx,
                ItemId::GNOMEBOWL.id(),
                ItemId::ONION.id(),
                arr!["you add the onion to the dough bowl".to_string(),],
            )?,
            GnomeMix::make(
                cx,
                ItemId::GNOMEBOWL.id(),
                ItemId::GNOME_SPICE.id(),
                arr!["you sprinkle some gnome spice over the dough bowl".to_string(),],
            )?,
            GnomeMix::make(
                cx,
                ItemId::GIANNE_DOUGH.id(),
                ItemId::GNOME_SPICE.id(),
                arr!["you sprinkle the spice into the dough".to_string(),],
            )?,
            GnomeMix::make(
                cx,
                ItemId::GIANNE_DOUGH.id(),
                ItemId::TOAD_LEGS.id(),
                arr!["you mix the toad's legs into the dough".to_string(),],
            )?,
            GnomeMix::make(
                cx,
                ItemId::GNOMECRUNCHIE.id(),
                ItemId::EQUA_LEAVES.id(),
                arr!["you sprinkle some leaves over the crunchies".to_string(),],
            )?,
            GnomeMix::make(
                cx,
                ItemId::KING_WORM.id(),
                ItemId::GNOME_SPICE.id(),
                arr!["you sprinkle some gnome spice over your worm".to_string(),],
            )?,
            GnomeMix::make(
                cx,
                ItemId::GNOMEBATTA.id(),
                ItemId::KING_WORM.id(),
                arr!["you add the king worms to the gnome batta".to_string(),],
            )?,
            GnomeMix::make(
                cx,
                ItemId::GNOMEBATTA.id(),
                ItemId::ONION.id(),
                arr!["you add the onion to the gnome batta".to_string(),],
            )?,
            GnomeMix::make(
                cx,
                ItemId::GNOMEBATTA.id(),
                ItemId::CABBAGE.id(),
                arr!["you add the Cabbage to the gnome batta".to_string(),],
            )?,
            GnomeMix::make(
                cx,
                ItemId::GNOMEBATTA.id(),
                ItemId::DWELLBERRIES.id(),
                arr!["you add the dwell berries to the gnome batta".to_string(),],
            )?,
            GnomeMix::make(
                cx,
                ItemId::GIANNE_DOUGH.id(),
                ItemId::CHOCOLATE_BAR.id(),
                arr!["you crumble the chocolate into the dough".to_string(),],
            )?,
            GnomeMix::make(
                cx,
                ItemId::GNOMECRUNCHIE.id(),
                ItemId::CHOCOLATE_DUST.id(),
                arr!["you sprinkle the chocolate dust over the crunchie".to_string(),],
            )?,
            GnomeMix::make(
                cx,
                ItemId::GNOMEBOWL.id(),
                ItemId::POTATO.id(),
                arr!["you add the potato to the dough bowl".to_string(),],
            )?,
            GnomeMix::make(
                cx,
                ItemId::GNOMEBOWL.id(),
                ItemId::TOAD_LEGS.id(),
                arr!["you add the taods legs to the gnome bowl".to_string(),],
            )?,
            GnomeMix::make(
                cx,
                ItemId::GNOMEBOWL.id(),
                ItemId::CHEESE.id(),
                arr!["you add the cheese to the dough bowl".to_string(),],
            )?,
            GnomeMix::make(
                cx,
                ItemId::GNOMEBOWL.id(),
                ItemId::DWELLBERRIES.id(),
                arr!["you add the dwell berries to the dough bowl".to_string(),],
            )?,
            GnomeMix::make(
                cx,
                ItemId::GIANNE_DOUGH.id(),
                ItemId::EQUA_LEAVES.id(),
                arr!["you mix the equaleaves into the dough".to_string(),],
            )?,
            GnomeMix::make(
                cx,
                ItemId::GIANNE_DOUGH.id(),
                ItemId::KING_WORM.id(),
                arr!["you mix the worm into the dough".to_string(),],
            )?,
            GnomeMix::make(
                cx,
                ItemId::GNOMECRUNCHIE.id(),
                ItemId::GNOME_SPICE.id(),
                arr!["you sprinkle some spice over the crunchies".to_string(),],
            )?,
            GnomeMix::make(
                cx,
                ItemId::GNOMEBATTA.id(),
                ItemId::DICED_ORANGE.id(),
                arr!["you sprinkle the orange chunks over the gnome batta".to_string(),],
            )?,
            GnomeMix::make(
                cx,
                ItemId::GNOMEBATTA.id(),
                ItemId::LIME_CHUNKS.id(),
                arr!["you sprinkle the lime chunks over the gnome batta".to_string(),],
            )?,
            GnomeMix::make(
                cx,
                ItemId::GNOMEBATTA.id(),
                ItemId::PINEAPPLE_CHUNKS.id(),
                arr!["you sprinkle the pineapple chunks over the gnome batta".to_string(),],
            )?,
            GnomeMix::make(
                cx,
                ItemId::GNOMEBATTA.id(),
                ItemId::GNOME_SPICE.id(),
                arr!["you sprinkle the gnome spice over the gnome batta".to_string(),],
            )?,
        ]))
    }
}
impl GnomeMix {
    fn make(cx: &Cx, item_one: i32, item_two: i32, messages: Arr<String>) -> Result<Rc<GnomeMixData>> {
        #[allow(unused_mut)]
        let mut this_item_id: i32 = 0;
        #[allow(unused_mut)]
        let mut this_item_id_other: i32 = 0;
        #[allow(unused_mut)]
        let mut this_messages: Option<Arr<String>> = None;
        this_item_id = item_one;
        this_item_id_other = item_two;
        this_messages = Some(messages.clone());
        Ok(Rc::new(GnomeMixData {
            item_id: Field::new(this_item_id),
            item_id_other: Field::new(this_item_id_other),
            messages: Field::new(this_messages),
        }))
    }
    /// This constant's fields.
    pub fn d(self, cx: &Cx) -> Result<Rc<GnomeMixData>> {
        Ok(cx.statics::<GnomeMixConstants>()?.0[self as usize].clone())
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
