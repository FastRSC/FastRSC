// Translated from fastrsc/content/plugins/authentic/minigames/gnomerestaurant/GnomeCooking.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::in_array_object_objects;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi_player_strs;
use fastrsc_content_api::api::plugins::functions::reset_gnome_cooking;
use fastrsc_content_api::api::plugins::functions::thinkbubble;
use fastrsc_content_api::api::plugins::triggers::op_inv_trigger::OpInvTrigger;
use fastrsc_content_api::api::plugins::triggers::use_loc_trigger::UseLocTrigger;
use fastrsc_content_api::api::util::rsc::formulae;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_java::format::Arg;

pub struct GnomeCooking {
    me: Weak<GnomeCooking>,
    pub gnomecrunchie: Field<i32>,
    pub choc_crunchie: Field<i32>,
    pub worm_crunchie: Field<i32>,
    pub toad_crunchie: Field<i32>,
    pub spicy_crunchie: Field<i32>,
    pub cheese_and_tomato_batta: Field<i32>,
    pub toad_batta: Field<i32>,
    pub worm_batta: Field<i32>,
    pub fruit_batta: Field<i32>,
    pub veg_batta: Field<i32>,
    pub choc_bomb: Field<i32>,
    pub vegball: Field<i32>,
    pub worm_hole: Field<i32>,
    pub tangled_toads_legs: Field<i32>,
    pub recipe_strings: Field<Arr<String>>,
}
impl GnomeCooking {
    pub fn new(cx: &Cx) -> Result<Rc<GnomeCooking>> {
        #[allow(unused_mut)]
        let mut this_gnomecrunchie: i32 = 0;
        #[allow(unused_mut)]
        let mut this_choc_crunchie: i32 = 1;
        #[allow(unused_mut)]
        let mut this_worm_crunchie: i32 = 2;
        #[allow(unused_mut)]
        let mut this_toad_crunchie: i32 = 3;
        #[allow(unused_mut)]
        let mut this_spicy_crunchie: i32 = 4;
        #[allow(unused_mut)]
        let mut this_cheese_and_tomato_batta: i32 = 5;
        #[allow(unused_mut)]
        let mut this_toad_batta: i32 = 6;
        #[allow(unused_mut)]
        let mut this_worm_batta: i32 = 7;
        #[allow(unused_mut)]
        let mut this_fruit_batta: i32 = 8;
        #[allow(unused_mut)]
        let mut this_veg_batta: i32 = 9;
        #[allow(unused_mut)]
        let mut this_choc_bomb: i32 = 10;
        #[allow(unused_mut)]
        let mut this_vegball: i32 = 11;
        #[allow(unused_mut)]
        let mut this_worm_hole: i32 = 12;
        #[allow(unused_mut)]
        let mut this_tangled_toads_legs: i32 = 13;
        #[allow(unused_mut)]
        let mut this_recipe_strings: Arr<String> = arr![
            text::format("%d!", &[Arg::Int(ItemId::GNOMECRUNCHIE_DOUGH.id()),])?,
            text::format(
                "%d%d-%d%d-%d%d-%d-%d-%d%d!",
                &[
                    Arg::Int(ItemId::CHOCOLATE_BAR.id()),
                    Arg::Int(ItemId::GIANNE_DOUGH.id()),
                    Arg::Int(ItemId::CHOCOLATE_BAR.id()),
                    Arg::Int(ItemId::GIANNE_DOUGH.id()),
                    Arg::Int(ItemId::GNOME_SPICE.id()),
                    Arg::Int(ItemId::GIANNE_DOUGH.id()),
                    Arg::Int(ItemId::GIANNE_DOUGH.id()),
                    Arg::Int(ItemId::GNOMECRUNCHIE_DOUGH.id()),
                    Arg::Int(ItemId::CHOCOLATE_DUST.id()),
                    Arg::Int(ItemId::GNOMECRUNCHIE.id()),
                ]
            )?,
            text::format(
                "%d%d-%d%d-%d%d-%d%d-%d-%d-%d%d!",
                &[
                    Arg::Int(ItemId::GNOME_SPICE.id()),
                    Arg::Int(ItemId::GIANNE_DOUGH.id()),
                    Arg::Int(ItemId::KING_WORM.id()),
                    Arg::Int(ItemId::GIANNE_DOUGH.id()),
                    Arg::Int(ItemId::KING_WORM.id()),
                    Arg::Int(ItemId::GIANNE_DOUGH.id()),
                    Arg::Int(ItemId::EQUA_LEAVES.id()),
                    Arg::Int(ItemId::GIANNE_DOUGH.id()),
                    Arg::Int(ItemId::GIANNE_DOUGH.id()),
                    Arg::Int(ItemId::GNOMECRUNCHIE_DOUGH.id()),
                    Arg::Int(ItemId::GNOME_SPICE.id()),
                    Arg::Int(ItemId::GNOMECRUNCHIE.id()),
                ]
            )?,
            text::format(
                "%d%d-%d%d-%d%d-%d-%d-%d%d!",
                &[
                    Arg::Int(ItemId::GNOME_SPICE.id()),
                    Arg::Int(ItemId::GIANNE_DOUGH.id()),
                    Arg::Int(ItemId::TOAD_LEGS.id()),
                    Arg::Int(ItemId::GIANNE_DOUGH.id()),
                    Arg::Int(ItemId::TOAD_LEGS.id()),
                    Arg::Int(ItemId::GIANNE_DOUGH.id()),
                    Arg::Int(ItemId::GIANNE_DOUGH.id()),
                    Arg::Int(ItemId::GNOMECRUNCHIE_DOUGH.id()),
                    Arg::Int(ItemId::EQUA_LEAVES.id()),
                    Arg::Int(ItemId::GNOMECRUNCHIE.id()),
                ]
            )?,
            text::format(
                "%d%d-%d%d-%d%d-%d%d-%d%d-%d-%d-%d%d!",
                &[
                    Arg::Int(ItemId::GNOME_SPICE.id()),
                    Arg::Int(ItemId::GIANNE_DOUGH.id()),
                    Arg::Int(ItemId::GNOME_SPICE.id()),
                    Arg::Int(ItemId::GIANNE_DOUGH.id()),
                    Arg::Int(ItemId::GNOME_SPICE.id()),
                    Arg::Int(ItemId::GIANNE_DOUGH.id()),
                    Arg::Int(ItemId::EQUA_LEAVES.id()),
                    Arg::Int(ItemId::GIANNE_DOUGH.id()),
                    Arg::Int(ItemId::EQUA_LEAVES.id()),
                    Arg::Int(ItemId::GIANNE_DOUGH.id()),
                    Arg::Int(ItemId::GIANNE_DOUGH.id()),
                    Arg::Int(ItemId::GNOMECRUNCHIE_DOUGH.id()),
                    Arg::Int(ItemId::GNOME_SPICE.id()),
                    Arg::Int(ItemId::GNOMECRUNCHIE.id()),
                ]
            )?,
            text::format(
                "%d%d-%d%d-%d-%d%d!",
                &[
                    Arg::Int(ItemId::CHEESE.id()),
                    Arg::Int(ItemId::GNOMEBATTA.id()),
                    Arg::Int(ItemId::TOMATO.id()),
                    Arg::Int(ItemId::GNOMEBATTA.id()),
                    Arg::Int(ItemId::GNOMEBATTA.id()),
                    Arg::Int(ItemId::EQUA_LEAVES.id()),
                    Arg::Int(ItemId::GNOMEBATTA.id()),
                ]
            )?,
            text::format(
                "%d%d-%d%d-%d%d-%d%d-%d!",
                &[
                    Arg::Int(ItemId::EQUA_LEAVES.id()),
                    Arg::Int(ItemId::TOAD_LEGS.id()),
                    Arg::Int(ItemId::GNOME_SPICE.id()),
                    Arg::Int(ItemId::TOAD_LEGS.id()),
                    Arg::Int(ItemId::TOAD_LEGS.id()),
                    Arg::Int(ItemId::GNOMEBATTA.id()),
                    Arg::Int(ItemId::CHEESE.id()),
                    Arg::Int(ItemId::GNOMEBATTA.id()),
                    Arg::Int(ItemId::GNOMEBATTA.id()),
                ]
            )?,
            text::format(
                "%d%d-%d%d-%d%d-%d-%d%d!",
                &[
                    Arg::Int(ItemId::GNOME_SPICE.id()),
                    Arg::Int(ItemId::KING_WORM.id()),
                    Arg::Int(ItemId::KING_WORM.id()),
                    Arg::Int(ItemId::GNOMEBATTA.id()),
                    Arg::Int(ItemId::CHEESE.id()),
                    Arg::Int(ItemId::GNOMEBATTA.id()),
                    Arg::Int(ItemId::GNOMEBATTA.id()),
                    Arg::Int(ItemId::EQUA_LEAVES.id()),
                    Arg::Int(ItemId::GNOMEBATTA.id()),
                ]
            )?,
            text::format(
                "%d%d-%d%d-%d%d-%d%d-%d-%d%d-%d%d-%d%d-%d%d!",
                &[
                    Arg::Int(ItemId::EQUA_LEAVES.id()),
                    Arg::Int(ItemId::GNOMEBATTA.id()),
                    Arg::Int(ItemId::EQUA_LEAVES.id()),
                    Arg::Int(ItemId::GNOMEBATTA.id()),
                    Arg::Int(ItemId::EQUA_LEAVES.id()),
                    Arg::Int(ItemId::GNOMEBATTA.id()),
                    Arg::Int(ItemId::EQUA_LEAVES.id()),
                    Arg::Int(ItemId::GNOMEBATTA.id()),
                    Arg::Int(ItemId::GNOMEBATTA.id()),
                    Arg::Int(ItemId::PINEAPPLE_CHUNKS.id()),
                    Arg::Int(ItemId::GNOMEBATTA.id()),
                    Arg::Int(ItemId::DICED_ORANGE.id()),
                    Arg::Int(ItemId::GNOMEBATTA.id()),
                    Arg::Int(ItemId::LIME_CHUNKS.id()),
                    Arg::Int(ItemId::GNOMEBATTA.id()),
                    Arg::Int(ItemId::GNOME_SPICE.id()),
                    Arg::Int(ItemId::GNOMEBATTA.id()),
                ]
            )?,
            text::format(
                "%d%d-%d%d-%d%d-%d%d-%d%d-%d-%d%d-%d-%d%d!",
                &[
                    Arg::Int(ItemId::ONION.id()),
                    Arg::Int(ItemId::GNOMEBATTA.id()),
                    Arg::Int(ItemId::TOMATO.id()),
                    Arg::Int(ItemId::GNOMEBATTA.id()),
                    Arg::Int(ItemId::TOMATO.id()),
                    Arg::Int(ItemId::GNOMEBATTA.id()),
                    Arg::Int(ItemId::CABBAGE.id()),
                    Arg::Int(ItemId::GNOMEBATTA.id()),
                    Arg::Int(ItemId::DWELLBERRIES.id()),
                    Arg::Int(ItemId::GNOMEBATTA.id()),
                    Arg::Int(ItemId::GNOMEBATTA.id()),
                    Arg::Int(ItemId::CHEESE.id()),
                    Arg::Int(ItemId::GNOMEBATTA.id()),
                    Arg::Int(ItemId::GNOMEBATTA.id()),
                    Arg::Int(ItemId::EQUA_LEAVES.id()),
                    Arg::Int(ItemId::GNOMEBATTA.id()),
                ]
            )?,
            text::format(
                "%d%d-%d%d-%d%d-%d%d-%d%d-%d-%d%d-%d%d-%d%d!",
                &[
                    Arg::Int(ItemId::CHOCOLATE_BAR.id()),
                    Arg::Int(ItemId::GNOMEBOWL.id()),
                    Arg::Int(ItemId::CHOCOLATE_BAR.id()),
                    Arg::Int(ItemId::GNOMEBOWL.id()),
                    Arg::Int(ItemId::CHOCOLATE_BAR.id()),
                    Arg::Int(ItemId::GNOMEBOWL.id()),
                    Arg::Int(ItemId::CHOCOLATE_BAR.id()),
                    Arg::Int(ItemId::GNOMEBOWL.id()),
                    Arg::Int(ItemId::EQUA_LEAVES.id()),
                    Arg::Int(ItemId::GNOMEBOWL.id()),
                    Arg::Int(ItemId::GNOMEBOWL.id()),
                    Arg::Int(ItemId::CREAM.id()),
                    Arg::Int(ItemId::GNOMEBOWL.id()),
                    Arg::Int(ItemId::CREAM.id()),
                    Arg::Int(ItemId::GNOMEBOWL.id()),
                    Arg::Int(ItemId::CHOCOLATE_DUST.id()),
                    Arg::Int(ItemId::GNOMEBOWL.id()),
                ]
            )?,
            text::format(
                "%d%d-%d%d-%d%d-%d%d-%d%d-%d-%d%d!",
                &[
                    Arg::Int(ItemId::ONION.id()),
                    Arg::Int(ItemId::GNOMEBOWL.id()),
                    Arg::Int(ItemId::ONION.id()),
                    Arg::Int(ItemId::GNOMEBOWL.id()),
                    Arg::Int(ItemId::POTATO.id()),
                    Arg::Int(ItemId::GNOMEBOWL.id()),
                    Arg::Int(ItemId::POTATO.id()),
                    Arg::Int(ItemId::GNOMEBOWL.id()),
                    Arg::Int(ItemId::GNOME_SPICE.id()),
                    Arg::Int(ItemId::GNOMEBOWL.id()),
                    Arg::Int(ItemId::GNOMEBOWL.id()),
                    Arg::Int(ItemId::EQUA_LEAVES.id()),
                    Arg::Int(ItemId::GNOMEBOWL.id()),
                ]
            )?,
            text::format(
                "%d%d-%d%d-%d%d-%d%d-%d%d-%d%d-%d%d-%d%d-%d-%d%d!",
                &[
                    Arg::Int(ItemId::KING_WORM.id()),
                    Arg::Int(ItemId::GNOMEBOWL.id()),
                    Arg::Int(ItemId::KING_WORM.id()),
                    Arg::Int(ItemId::GNOMEBOWL.id()),
                    Arg::Int(ItemId::KING_WORM.id()),
                    Arg::Int(ItemId::GNOMEBOWL.id()),
                    Arg::Int(ItemId::KING_WORM.id()),
                    Arg::Int(ItemId::GNOMEBOWL.id()),
                    Arg::Int(ItemId::KING_WORM.id()),
                    Arg::Int(ItemId::GNOMEBOWL.id()),
                    Arg::Int(ItemId::KING_WORM.id()),
                    Arg::Int(ItemId::GNOMEBOWL.id()),
                    Arg::Int(ItemId::ONION.id()),
                    Arg::Int(ItemId::GNOMEBOWL.id()),
                    Arg::Int(ItemId::ONION.id()),
                    Arg::Int(ItemId::GNOMEBOWL.id()),
                    Arg::Int(ItemId::GNOME_SPICE.id()),
                    Arg::Int(ItemId::GNOMEBOWL.id()),
                    Arg::Int(ItemId::GNOMEBOWL.id()),
                    Arg::Int(ItemId::EQUA_LEAVES.id()),
                    Arg::Int(ItemId::GNOMEBOWL.id()),
                ]
            )?,
            text::format(
                "%d%d-%d%d-%d%d-%d%d-%d%d-%d%d-%d%d-%d%d-%d%d-%d%d-%d%d-%d%d-%d!",
                &[
                    Arg::Int(ItemId::CHEESE.id()),
                    Arg::Int(ItemId::GNOMEBOWL.id()),
                    Arg::Int(ItemId::CHEESE.id()),
                    Arg::Int(ItemId::GNOMEBOWL.id()),
                    Arg::Int(ItemId::TOAD_LEGS.id()),
                    Arg::Int(ItemId::GNOMEBOWL.id()),
                    Arg::Int(ItemId::TOAD_LEGS.id()),
                    Arg::Int(ItemId::GNOMEBOWL.id()),
                    Arg::Int(ItemId::TOAD_LEGS.id()),
                    Arg::Int(ItemId::GNOMEBOWL.id()),
                    Arg::Int(ItemId::TOAD_LEGS.id()),
                    Arg::Int(ItemId::GNOMEBOWL.id()),
                    Arg::Int(ItemId::TOAD_LEGS.id()),
                    Arg::Int(ItemId::GNOMEBOWL.id()),
                    Arg::Int(ItemId::EQUA_LEAVES.id()),
                    Arg::Int(ItemId::GNOMEBOWL.id()),
                    Arg::Int(ItemId::EQUA_LEAVES.id()),
                    Arg::Int(ItemId::GNOMEBOWL.id()),
                    Arg::Int(ItemId::DWELLBERRIES.id()),
                    Arg::Int(ItemId::GNOMEBOWL.id()),
                    Arg::Int(ItemId::GNOME_SPICE.id()),
                    Arg::Int(ItemId::GNOMEBOWL.id()),
                    Arg::Int(ItemId::GNOME_SPICE.id()),
                    Arg::Int(ItemId::GNOMEBOWL.id()),
                    Arg::Int(ItemId::GNOMEBOWL.id()),
                ]
            )?,
        ];
        Ok(Rc::new_cyclic(|me| GnomeCooking {
            me: me.clone(),
            gnomecrunchie: Field::new(this_gnomecrunchie),
            choc_crunchie: Field::new(this_choc_crunchie),
            worm_crunchie: Field::new(this_worm_crunchie),
            toad_crunchie: Field::new(this_toad_crunchie),
            spicy_crunchie: Field::new(this_spicy_crunchie),
            cheese_and_tomato_batta: Field::new(this_cheese_and_tomato_batta),
            toad_batta: Field::new(this_toad_batta),
            worm_batta: Field::new(this_worm_batta),
            fruit_batta: Field::new(this_fruit_batta),
            veg_batta: Field::new(this_veg_batta),
            choc_bomb: Field::new(this_choc_bomb),
            vegball: Field::new(this_vegball),
            worm_hole: Field::new(this_worm_hole),
            tangled_toads_legs: Field::new(this_tangled_toads_legs),
            recipe_strings: Field::new(this_recipe_strings),
        }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<GnomeCooking> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn can_cook(&self, cx: &Cx, item: Item, object: GameObject) -> Result<bool> {
        for c in GnomeCook::values().to_vec() {
            if (item.get_catalog_id(cx)? == c.d(cx)?.uncooked_id.get())
                && in_array_object_objects(cx, Obj::from(object.get_id(cx)?), &[Obj::from(119)])?
            {
                return Ok(true);
            }
        }
        return Ok(false);
    }
    pub async fn handle_gnome_cooking(&self, cx: &Cx, item: Item, player: Player, object: GameObject) -> Result<()> {
        let mut gc: Option<GnomeCook> = None;
        for c in GnomeCook::values().to_vec() {
            if (item.get_catalog_id(cx)? == c.d(cx)?.uncooked_id.get())
                && in_array_object_objects(cx, Obj::from(object.get_id(cx)?), &[Obj::from(119)])?
            {
                gc = Some(c);
            }
        }
        // NOTE: THERE ARE NO REQUIREMENT TO COOK THE DOUGH ONLY TO MOULD IT.
        thinkbubble(cx, Some(item))?;
        player.play_sound(cx, "cooking")?;
        if player.get_carried_items(cx)?.remove(cx, Some(item))? > ((-1) as i64) {
            mes(cx, &[nn(&nn(&gc)?.d(cx)?.messages.get())?.get(0)?.as_str()])?;
            delay(cx, 5).await?;
            if !self.burn_food(
                cx,
                player,
                item.get_catalog_id(cx)?,
                player.get_skills(cx)?.get_level(cx, skill::cooking(cx)?.id(cx)?)?,
            )? {
                player.message(cx, Some(&nn(&nn(&gc)?.d(cx)?.messages.get())?.get(1)?))?;
                // Cooking Gnomebatta and Gnomebowl base
                if (item.get_catalog_id(cx)? == ItemId::GNOMEBATTA_DOUGH.id())
                    || (item.get_catalog_id(cx)? == ItemId::GNOMEBOWL_DOUGH.id())
                {
                    give(cx, Some(player), nn(&gc)?.d(cx)?.cooked_id.get(), 1)?;
                    return Ok(());
                }
                // Successful recipe
                let recipe_success: bool = self.add_gnome_recipe_cache(cx, player, -1, item.get_catalog_id(cx)?)?;
                if recipe_success {
                    player.inc_exp(cx, skill::cooking(cx)?.id(cx)?, nn(&gc)?.d(cx)?.experience.get(), true)?;
                    // Toad Batta
                    if player.get_cache(cx)?.get_string(cx, "gnome_recipe")?
                        == self.recipe_strings.get().get(self.toad_batta.get())?.as_str()
                    {
                        give(cx, Some(player), ItemId::TOAD_BATTA.id(), 1)?;
                        reset_gnome_cooking(cx, player)?;
                    } else {
                        // Tangled Toads Legs
                        if player.get_cache(cx)?.get_string(cx, "gnome_recipe")?
                            == self.recipe_strings.get().get(self.tangled_toads_legs.get())?.as_str()
                        {
                            give(cx, Some(player), ItemId::TANGLED_TOADS_LEGS.id(), 1)?;
                            reset_gnome_cooking(cx, player)?;
                        } else {
                            // Basic baking
                            if ((nn(&gc)?.d(cx)?.cooked_id.get() == ItemId::GNOMEBATTA.id())
                                || (nn(&gc)?.d(cx)?.cooked_id.get() == ItemId::GNOMEBOWL.id()))
                                || (nn(&gc)?.d(cx)?.cooked_id.get() == ItemId::GNOMECRUNCHIE.id())
                            {
                                give(cx, Some(player), nn(&gc)?.d(cx)?.cooked_id.get(), 1)?;
                            }
                        }
                    }
                }
            } else {
                give(cx, Some(player), nn(&gc)?.d(cx)?.burnt_id.get(), 1)?;
                player.message(cx, Some(&nn(&nn(&gc)?.d(cx)?.messages.get())?.get(2)?))?;
                reset_gnome_cooking(cx, player)?;
            }
        }
        Ok(())
    }
    pub async fn mould_dough(&self, cx: &Cx, item: Item, player: Player) -> Result<bool> {
        if ((((player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::GNOMEBATTA_DOUGH.id(), Some(false))?
            || player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::GNOMEBOWL_DOUGH.id(), Some(false))?)
            || player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::GNOMECRUNCHIE_DOUGH.id(), Some(false))?)
            || player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::GNOMEBATTA.id(), Some(false))?)
            || player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::GNOMEBOWL.id(), Some(false))?)
            || player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::GNOMECRUNCHIE.id(), Some(false))?
        {
            mes(cx, &["you need to finish, eat or drop the unfinished dish you hold"])?;
            delay(cx, 3).await?;
            player.message(cx, Some("before you can make another - giannes rules"))?;
            return Ok(false);
        }
        player.message(cx, Some("which shape would you like to mould"))?;
        let menu: i32 = multi_player_strs(cx, player, &["gnomebatta", "gnomebowl", "gnomecrunchie"]).await?;
        if menu != (-1) {
            player.set_option(cx, -1)?;
            if menu == 0 {
                if player.get_skills(cx)?.get_level(cx, skill::cooking(cx)?.id(cx)?)? < 25 {
                    player.message(cx, Some("you need a cooking level of 25 to mould dough batta's"))?;
                    return Ok(false);
                }
                thinkbubble(cx, Some(item))?;
                // The dough may be gone by the answer to the menu, a deliberate deviation (design §2, U179).
                if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, item.get_catalog_id(cx)?)?))?
                    == ((-1) as i64)
                {
                    return Ok(false);
                }
                mes(cx, &["you attempt to mould the dough into a gnomebatta"])?;
                delay(cx, 5).await?;
                player.message(cx, Some("You manage to make some gnome batta dough"))?;
                give(cx, Some(player), ItemId::GNOMEBATTA_DOUGH.id(), 1)?;
                // Add Gianne Dough to our current recipe
                self.add_gnome_recipe_cache(cx, player, -1, ItemId::GIANNE_DOUGH.id())?;
            } else if menu == 1 {
                if player.get_skills(cx)?.get_level(cx, skill::cooking(cx)?.id(cx)?)? < 30 {
                    player.message(cx, Some("you need a cooking level of 30 to mould dough bowls"))?;
                    return Ok(false);
                }
                thinkbubble(cx, Some(item))?;
                // The dough may be gone by the answer to the menu, a deliberate deviation (design §2, U179).
                if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, item.get_catalog_id(cx)?)?))?
                    == ((-1) as i64)
                {
                    return Ok(false);
                }
                mes(cx, &["you attempt to mould the dough into a gnome bowl"])?;
                delay(cx, 5).await?;
                player.message(cx, Some("You manage to make some gnome bowl dough"))?;
                give(cx, Some(player), ItemId::GNOMEBOWL_DOUGH.id(), 1)?;
                // Add Gianne Dough to our current recipe
                self.add_gnome_recipe_cache(cx, player, -1, ItemId::GIANNE_DOUGH.id())?;
            } else if menu == 2 {
                if player.get_skills(cx)?.get_level(cx, skill::cooking(cx)?.id(cx)?)? < 15 {
                    player.message(cx, Some("you need a cooking level of 15 to mould crunchies"))?;
                    return Ok(false);
                }
                thinkbubble(cx, Some(item))?;
                // The dough may be gone by the answer to the menu, a deliberate deviation (design §2, U179).
                if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, item.get_catalog_id(cx)?)?))?
                    == ((-1) as i64)
                {
                    return Ok(false);
                }
                mes(cx, &["you attempt to mould the dough into gnome crunchies"])?;
                delay(cx, 5).await?;
                player.message(cx, Some("You manage to make some gnome crunchies dough"))?;
                give(cx, Some(player), ItemId::GNOMECRUNCHIE_DOUGH.id(), 1)?;
                // Add Gianne Dough to our current recipe
                self.add_gnome_recipe_cache(cx, player, -1, ItemId::GIANNE_DOUGH.id())?;
            }
            player.inc_exp(cx, skill::cooking(cx)?.id(cx)?, 100, true)?;
        }
        return Ok(true);
    }
    pub fn burn_food(&self, cx: &Cx, player: Player, item_id: i32, my_cooking_lvl: i32) -> Result<bool> {
        return Ok(formulae::burn_food(cx, player, item_id, my_cooking_lvl)?);
    }
    pub fn add_gnome_recipe_cache(&self, cx: &Cx, player: Player, base_id: i32, action_id: i32) -> Result<bool> {
        let mut recipe_string: String = "".to_string();
        // Get a stored recipe if one exists
        if player.get_cache(cx)?.has_key(cx, Some("gnome_recipe"))? {
            recipe_string = format!("{}-", player.get_cache(cx)?.get_string(cx, "gnome_recipe")?);
        }
        // Base ID is -1 for moulding and baking AKA an empty string.
        let mut base_id_string: String = "".to_string();
        if base_id == (-1) {
            base_id_string = format!("{}", action_id);
        } else {
            base_id_string = format!("{}{}", action_id, base_id);
        }
        recipe_string = format!("{}{}", recipe_string.clone(), base_id_string);
        // If we are just moulding or cooking the dough,
        // we do not need to begin a recipe string.
        // Gnomecrunchie is allowed because the mould happens later in the recipes.
        if (text::length(&recipe_string) == 3)
            && (!(recipe_string == format!("{}", ItemId::GNOMECRUNCHIE_DOUGH.id()).as_str()))
        {
            return Ok(false);
        }
        // Check recipe against cookbook to ensure we are still following a recipe and not starting a new one.
        let mut alternate_recipestring: String = "".to_string();
        for recipe in self.recipe_strings.get().to_vec() {
            // Completed
            if recipe == format!("{}!", recipe_string).as_str() {
                player.get_cache(cx)?.store_str_str(cx, Some("gnome_recipe"), Some(&format!("{}!", recipe_string)))?;
                return Ok(true);
            }
            // Partially complete
            if recipe.starts_with(recipe_string.as_str()) {
                player.get_cache(cx)?.store_str_str(cx, Some("gnome_recipe"), Some(&recipe_string))?;
                return Ok(true);
            }
            if (alternate_recipestring == "") && recipe.starts_with(base_id_string.as_str()) {
                alternate_recipestring = base_id_string.clone();
            }
        }
        player.get_cache(cx)?.store_str_str(cx, Some("gnome_recipe"), Some(&base_id_string))?;
        return Ok(false);
    }
}
impl OpInvTrigger for GnomeCooking {
    fn on_op_inv<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item: Item,
        command: String,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if item.get_catalog_id(cx)? == ItemId::GIANNE_DOUGH.id() {
                self.mould_dough(cx, item, player).await?;
            }
            Ok(())
        })
    }
    fn block_op_inv(&self, cx: &Cx, player: Player, inv_index: i32, item: Item, command: String) -> Result<bool> {
        return Ok(item.get_catalog_id(cx)? == ItemId::GIANNE_DOUGH.id());
    }
}
impl UseLocTrigger for GnomeCooking {
    fn block_use_loc(&self, cx: &Cx, player: Player, obj: GameObject, item: Item) -> Result<bool> {
        return Ok(self.can_cook(cx, item, obj)?);
    }
    fn on_use_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            self.handle_gnome_cooking(cx, item, player, obj).await?;
            Ok(())
        })
    }
}
// 0 Gnomecrunchie
// 1 Choc crunchies
// Step One: Chocolate bar on Gianne Dough
// Step Two: Chocolate bar on Gianne Dough
// Step Three: Gnome Spice on Gianne Dough
// Step Four: Mould Gianne Dough
// Step Five: Bake Gnomecrunchie Dough
// Step Six: Chocolate Dust on Gnomecrunchie
// 2 Worm crunchies
// Step One: Gnome Spice on Gianne Dough
// Step Two: King Worm on Gianne Dough
// Step Three: King Worm on Gianne Dough
// Step Four: Equa Leaves on Gianne Dough
// Step Five: Mould Gianne Dough
// Step Six: Bake Gnomecrunchie Dough
// Step Seven: Gnome Spice on Gnomecrunchie
// 3 Toad crunchies
// Step One: Gnome Spice on Gianne Dough
// Step Two: Toad Legs on Gianne Dough
// Step Three: Toad Legs on Gianne Dough
// Step Four: Mould Gianne Dough
// Step Five: Bake Gnomecrunchie Dough
// Step Six: Equa Leaves on Gnomecrunchie
// 4 Spicy crunchies
// Step One: Gnome Spice on Gianne Dough
// Step Two: Gnome Spice on Gianne Dough
// Step Three: Gnome Spice on Gianne Dough
// Step Four: Equa Leaves on Gianne Dough
// Step Five: Equa Leaves on Gianne Dough
// Step Six: Mould Gianne Dough
// Step Seven: Bake Gnomecrunchie Dough
// Step Eight: Gnome Spice on Gnomecrunchie
// 5 Cheese and tomato batta
// Step One: Cheese on Gnomebatta
// Step Two: Tomato on Gnomebatta
// Step Three: Bake Gnomebatta
// Step Four: Equa Leaves on Gnomebatta
// 6 Toad batta (use equa leaves and gnome spice on toad legs)
// Step One: Equa Leaves on Toad Legs
// Step Two: Gnome Spice on Toad Legs
// Step Three: Toad Legs on Gnomebatta
// Step Four: Cheese on Gnomebatta
// Step Five: Bake Gnomebatta
// 7 Worm batta (use gnome spice on king worm)
// Step One: Gnome Spice on King Worm
// Step Two: King Worm on Gnomebatta
// Step Three: Cheese on Gnomebatta
// Step Four: Bake Gnomebatta
// Step Five: Equa Leaves on Gnomebatta
// 8 Fruit batta
// Step One: Equa Leaves on Gnomebatta
// Step Two: Equa Leaves on Gnomebatta
// Step Three: Equa Leaves on Gnomebatta
// Step Four: Equa Leaves on Gnomebatta
// Step Five: Bake Gnomebatta
// Step Six: Pineapple Chunks on Gnomebatta
// Step Seven: Diced Orange on Gnomebatta
// Step Eight: Lime Chunks on Gnomebatta
// Step Nine: Gnome Spice on Gnomebatta
// 9 Veg batta
// Step One: Onion on Gnomebatta
// Step Two: Tomato on Gnomebatta
// Step Three: Tomato on Gnomebatta
// Step Four: Cabbage on Gnomebatta
// Step Five: Dwellberries on Gnomebatta
// Step Six: Bake Gnomebatta
// Step Seven: Cheese on Gnomebatta
// Step Eight: Bake Gnomebatta
// Step Nine: Equa Leaves on Gnomebatta
// 10 Choc bomb
// Step One: Chocolate Bar on Gnomebowl
// Step Two: Chocolate Bar on Gnomebowl
// Step Three: Chocolate Bar on Gnomebowl
// Step Four: Chocolate Bar on Gnomebowl
// Step Five: Equa Leaves on Gnomebowl
// Step Six: Bake Gnomebowl
// Step Seven: Cream on Gnomebowl
// Step Eight: Cream on Gnomebowl
// Step Nine: Chocolate Dust on Gnomebowl
// 11 VegBall
// Step One: Onion on Gnomebowl
// Step Two: Onion on Gnomebowl
// Step Three: Potato on Gnomebowl
// Step Four: Potato on Gnomebowl
// Step Five: Gnome Spice on Gnomebowl
// Step Six: Bake Gnomebowl
// Step Seven: Equa Leaves on Gnomebowl
// 12 Worm hole
// Step One: King Worm on Gnomebowl
// Step Two: King Worm on Gnomebowl
// Step Three: King Worm on Gnomebowl
// Step Four: King Worm on Gnomebowl
// Step Five: King Worm on Gnomebowl
// Step Six: King Worm on Gnomebowl
// Step Seven: Onion on Gnomebowl
// Step Eight: Onion on Gnomebowl
// Step Nine: Gnome Spice on Gnomebowl
// Step Ten: Bake Gnomebowl
// Step Eleven: Equa Leaves on Gnomebowl
// 13 Tangled toads legs (Twisted toads legs)
// Step One: Cheese on Gnomebowl
// Step Two: Cheese on Gnomebowl
// Step Three: Toad Legs on Gnomebowl
// Step Four: Toad Legs on Gnomebowl
// Step Five: Toad Legs on Gnomebowl
// Step Six: Toad Legs on Gnomebowl
// Step Seven: Toad Legs on Gnomebowl
// Step Eight: Equa Leaves on Gnomebowl
// Step Nine: Equa Leaves on Gnomebowl
// Step Ten: Dwellberries on Gnomebowl
// Step Eleven: Gnome Spice on Gnomebowl
// Step Twelve: Gnome Spice on Gnomebowl
// Step Thirteen: Bake Gnomebowl
java_enum!(GnomeCook {
    GNOME_BATTA_DOUGH,
    GNOME_BOWL_DOUGH,
    GNOME_CRUNCHIE_DOUGH,
    GNOME_BATTA_ALREADY_COOKED,
    GNOME_BOWL_ALREADY_COOKED
});
/// The fields of a constant of `GnomeCook`.
pub struct GnomeCookData {
    pub uncooked_id: Field<i32>,
    pub cooked_id: Field<i32>,
    pub burnt_id: Field<i32>,
    pub experience: Field<i32>,
    pub required_level: Field<i32>,
    pub messages: Field<Option<Arr<String>>>,
}
/// The constants' fields in declaration order, one set per world: made at first use, as the enum's class is initialized.
pub struct GnomeCookConstants(Vec<Rc<GnomeCookData>>);
impl Statics for GnomeCookConstants {
    fn init(cx: &Cx) -> Result<Self> {
        Ok(GnomeCookConstants(vec![
            GnomeCook::make(
                cx,
                ItemId::GNOMEBATTA_DOUGH.id(),
                ItemId::GNOMEBATTA.id(),
                ItemId::BURNT_GNOMEBATTA.id(),
                120,
                1,
                arr![
                    "You cook the gnome batta in the oven...".to_string(),
                    "You remove the gnome batta from the oven".to_string(),
                    "You accidentally burn the gnome batta".to_string(),
                ],
            )?,
            GnomeCook::make(
                cx,
                ItemId::GNOMEBOWL_DOUGH.id(),
                ItemId::GNOMEBOWL.id(),
                ItemId::BURNT_GNOMEBOWL.id(),
                120,
                1,
                arr![
                    "You cook the gnome bowl in the oven...".to_string(),
                    "You remove the gnome bowl from the oven".to_string(),
                    "You accidentally burn the gnome bbowl".to_string(),
                ],
            )?,
            GnomeCook::make(
                cx,
                ItemId::GNOMECRUNCHIE_DOUGH.id(),
                ItemId::GNOMECRUNCHIE.id(),
                ItemId::BURNT_GNOMECRUNCHIE.id(),
                120,
                1,
                arr![
                    "You cook the gnome crunchie in the oven...".to_string(),
                    "You remove the gnome crunchie from the oven".to_string(),
                    "You accidentally burn the gnome crunchie".to_string(),
                ],
            )?,
            GnomeCook::make(
                cx,
                ItemId::GNOMEBATTA.id(),
                ItemId::GNOMEBATTA.id(),
                ItemId::BURNT_GNOMEBATTA.id(),
                120,
                1,
                arr![
                    "You cook the gnome batta in the oven...".to_string(),
                    "You remove the gnome batta from the oven".to_string(),
                    "You accidentally burn the gnome batta".to_string(),
                ],
            )?,
            GnomeCook::make(
                cx,
                ItemId::GNOMEBOWL.id(),
                ItemId::GNOMEBOWL.id(),
                ItemId::BURNT_GNOMEBOWL.id(),
                120,
                1,
                arr![
                    "You cook the gnome bowl in the oven...".to_string(),
                    "You remove the gnome bowl from the oven".to_string(),
                    "You accidentally burn the gnome bbowl".to_string(),
                ],
            )?,
        ]))
    }
}
impl GnomeCook {
    fn make(
        cx: &Cx,
        uncooked_id: i32,
        cooked_id: i32,
        burnt_id: i32,
        experience: i32,
        reqlevel: i32,
        cooking_messages: Arr<String>,
    ) -> Result<Rc<GnomeCookData>> {
        #[allow(unused_mut)]
        let mut this_uncooked_id: i32 = 0;
        #[allow(unused_mut)]
        let mut this_cooked_id: i32 = 0;
        #[allow(unused_mut)]
        let mut this_burnt_id: i32 = 0;
        #[allow(unused_mut)]
        let mut this_experience: i32 = 0;
        #[allow(unused_mut)]
        let mut this_required_level: i32 = 0;
        #[allow(unused_mut)]
        let mut this_messages: Option<Arr<String>> = None;
        this_uncooked_id = uncooked_id;
        this_cooked_id = cooked_id;
        this_burnt_id = burnt_id;
        this_experience = experience;
        this_required_level = reqlevel;
        this_messages = Some(cooking_messages.clone());
        Ok(Rc::new(GnomeCookData {
            uncooked_id: Field::new(this_uncooked_id),
            cooked_id: Field::new(this_cooked_id),
            burnt_id: Field::new(this_burnt_id),
            experience: Field::new(this_experience),
            required_level: Field::new(this_required_level),
            messages: Field::new(this_messages),
        }))
    }
    /// This constant's fields.
    pub fn d(self, cx: &Cx) -> Result<Rc<GnomeCookData>> {
        Ok(cx.statics::<GnomeCookConstants>()?.0[self as usize].clone())
    }
}
