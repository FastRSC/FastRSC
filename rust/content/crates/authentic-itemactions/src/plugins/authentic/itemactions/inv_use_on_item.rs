// Translated from fastrsc/content/plugins/authentic/itemactions/InvUseOnItem.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::compare_items_ids;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::triggers::use_inv_trigger::UseInvTrigger;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct InvUseOnItem {
    me: Weak<InvUseOnItem>,
    pub cape_dye: Field<Arr<Rc<CapeDye>>>,
}
impl InvUseOnItem {
    pub fn new(cx: &Cx) -> Result<Rc<InvUseOnItem>> {
        #[allow(unused_mut)]
        let mut this_cape_dye: Arr<Rc<CapeDye>> = arr![
            CapeDye::new(
                cx,
                ItemId::BLACK_CAPE.id(),
                ItemId::REDDYE.id(),
                ItemId::RED_CAPE.id(),
                "You dye the black cape red".to_string()
            )?,
            CapeDye::new(
                cx,
                ItemId::BLACK_CAPE.id(),
                ItemId::YELLOWDYE.id(),
                ItemId::YELLOW_CAPE.id(),
                "You dye the black cape yellow".to_string()
            )?,
            CapeDye::new(
                cx,
                ItemId::BLACK_CAPE.id(),
                ItemId::BLUEDYE.id(),
                ItemId::BLUE_CAPE.id(),
                "You dye the black cape blue".to_string()
            )?,
            CapeDye::new(
                cx,
                ItemId::BLACK_CAPE.id(),
                ItemId::ORANGEDYE.id(),
                ItemId::ORANGE_CAPE.id(),
                "You dye the black cape orange".to_string()
            )?,
            CapeDye::new(
                cx,
                ItemId::BLACK_CAPE.id(),
                ItemId::GREENDYE.id(),
                ItemId::GREEN_CAPE.id(),
                "You dye the black cape green".to_string()
            )?,
            CapeDye::new(
                cx,
                ItemId::BLACK_CAPE.id(),
                ItemId::PURPLEDYE.id(),
                ItemId::PURPLE_CAPE.id(),
                "You dye the black cape purple".to_string()
            )?,
            CapeDye::new(
                cx,
                ItemId::RED_CAPE.id(),
                ItemId::YELLOWDYE.id(),
                ItemId::YELLOW_CAPE.id(),
                "You dye the red cape yellow".to_string()
            )?,
            CapeDye::new(
                cx,
                ItemId::RED_CAPE.id(),
                ItemId::BLUEDYE.id(),
                ItemId::BLUE_CAPE.id(),
                "You dye the red cape blue".to_string()
            )?,
            CapeDye::new(
                cx,
                ItemId::RED_CAPE.id(),
                ItemId::ORANGEDYE.id(),
                ItemId::ORANGE_CAPE.id(),
                "You dye the red cape orange".to_string()
            )?,
            CapeDye::new(
                cx,
                ItemId::RED_CAPE.id(),
                ItemId::GREENDYE.id(),
                ItemId::GREEN_CAPE.id(),
                "You dye the red cape green".to_string()
            )?,
            CapeDye::new(
                cx,
                ItemId::RED_CAPE.id(),
                ItemId::PURPLEDYE.id(),
                ItemId::PURPLE_CAPE.id(),
                "You dye the red cape purple".to_string()
            )?,
            CapeDye::new(
                cx,
                ItemId::BLUE_CAPE.id(),
                ItemId::YELLOWDYE.id(),
                ItemId::YELLOW_CAPE.id(),
                "You dye the blue cape yellow".to_string()
            )?,
            CapeDye::new(
                cx,
                ItemId::BLUE_CAPE.id(),
                ItemId::REDDYE.id(),
                ItemId::RED_CAPE.id(),
                "You dye the blue cape red".to_string()
            )?,
            CapeDye::new(
                cx,
                ItemId::BLUE_CAPE.id(),
                ItemId::ORANGEDYE.id(),
                ItemId::ORANGE_CAPE.id(),
                "You dye the blue cape orange".to_string()
            )?,
            CapeDye::new(
                cx,
                ItemId::BLUE_CAPE.id(),
                ItemId::GREENDYE.id(),
                ItemId::GREEN_CAPE.id(),
                "You dye the blue cape green".to_string()
            )?,
            CapeDye::new(
                cx,
                ItemId::BLUE_CAPE.id(),
                ItemId::PURPLEDYE.id(),
                ItemId::PURPLE_CAPE.id(),
                "You dye the blue cape purple".to_string()
            )?,
            CapeDye::new(
                cx,
                ItemId::YELLOW_CAPE.id(),
                ItemId::REDDYE.id(),
                ItemId::RED_CAPE.id(),
                "You dye the yellow cape red".to_string()
            )?,
            CapeDye::new(
                cx,
                ItemId::YELLOW_CAPE.id(),
                ItemId::BLUEDYE.id(),
                ItemId::BLUE_CAPE.id(),
                "You dye the yellow cape blue".to_string()
            )?,
            CapeDye::new(
                cx,
                ItemId::YELLOW_CAPE.id(),
                ItemId::ORANGEDYE.id(),
                ItemId::ORANGE_CAPE.id(),
                "You dye the yellow cape orange".to_string()
            )?,
            CapeDye::new(
                cx,
                ItemId::YELLOW_CAPE.id(),
                ItemId::GREENDYE.id(),
                ItemId::GREEN_CAPE.id(),
                "You dye the yellow cape green".to_string()
            )?,
            CapeDye::new(
                cx,
                ItemId::YELLOW_CAPE.id(),
                ItemId::PURPLEDYE.id(),
                ItemId::PURPLE_CAPE.id(),
                "You dye the yellow cape purple".to_string()
            )?,
            CapeDye::new(
                cx,
                ItemId::GREEN_CAPE.id(),
                ItemId::REDDYE.id(),
                ItemId::RED_CAPE.id(),
                "You dye the green cape red".to_string()
            )?,
            CapeDye::new(
                cx,
                ItemId::GREEN_CAPE.id(),
                ItemId::YELLOWDYE.id(),
                ItemId::YELLOW_CAPE.id(),
                "You dye the green cape yellow".to_string()
            )?,
            CapeDye::new(
                cx,
                ItemId::GREEN_CAPE.id(),
                ItemId::BLUEDYE.id(),
                ItemId::BLUE_CAPE.id(),
                "You dye the green cape blue".to_string()
            )?,
            CapeDye::new(
                cx,
                ItemId::GREEN_CAPE.id(),
                ItemId::ORANGEDYE.id(),
                ItemId::ORANGE_CAPE.id(),
                "You dye the green cape orange".to_string()
            )?,
            CapeDye::new(
                cx,
                ItemId::GREEN_CAPE.id(),
                ItemId::PURPLEDYE.id(),
                ItemId::PURPLE_CAPE.id(),
                "You dye the green cape purple".to_string()
            )?,
            CapeDye::new(
                cx,
                ItemId::ORANGE_CAPE.id(),
                ItemId::REDDYE.id(),
                ItemId::RED_CAPE.id(),
                "You dye the orange cape red".to_string()
            )?,
            CapeDye::new(
                cx,
                ItemId::ORANGE_CAPE.id(),
                ItemId::YELLOWDYE.id(),
                ItemId::YELLOW_CAPE.id(),
                "You dye the orange cape yellow".to_string()
            )?,
            CapeDye::new(
                cx,
                ItemId::ORANGE_CAPE.id(),
                ItemId::BLUEDYE.id(),
                ItemId::BLUE_CAPE.id(),
                "You dye the orange cape blue".to_string()
            )?,
            CapeDye::new(
                cx,
                ItemId::ORANGE_CAPE.id(),
                ItemId::GREENDYE.id(),
                ItemId::GREEN_CAPE.id(),
                "You dye the orange cape green".to_string()
            )?,
            CapeDye::new(
                cx,
                ItemId::ORANGE_CAPE.id(),
                ItemId::PURPLEDYE.id(),
                ItemId::PURPLE_CAPE.id(),
                "You dye the orange cape purple".to_string()
            )?,
            CapeDye::new(
                cx,
                ItemId::PURPLE_CAPE.id(),
                ItemId::REDDYE.id(),
                ItemId::RED_CAPE.id(),
                "You dye the purple cape red".to_string()
            )?,
            CapeDye::new(
                cx,
                ItemId::PURPLE_CAPE.id(),
                ItemId::YELLOWDYE.id(),
                ItemId::YELLOW_CAPE.id(),
                "You dye the purple cape yellow".to_string()
            )?,
            CapeDye::new(
                cx,
                ItemId::PURPLE_CAPE.id(),
                ItemId::BLUEDYE.id(),
                ItemId::BLUE_CAPE.id(),
                "You dye the purple cape blue".to_string()
            )?,
            CapeDye::new(
                cx,
                ItemId::PURPLE_CAPE.id(),
                ItemId::ORANGEDYE.id(),
                ItemId::ORANGE_CAPE.id(),
                "You dye the purple cape orange".to_string()
            )?,
            CapeDye::new(
                cx,
                ItemId::PURPLE_CAPE.id(),
                ItemId::GREENDYE.id(),
                ItemId::GREEN_CAPE.id(),
                "You dye the purple cape green".to_string()
            )?,
        ];
        Ok(Rc::new_cyclic(|me| InvUseOnItem { me: me.clone(), cape_dye: Field::new(this_cape_dye) }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<InvUseOnItem> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn is_map_piece(&self, cx: &Cx, item: Item) -> Result<bool> {
        return Ok(((item.get_catalog_id(cx)? == ItemId::MAP_PIECE_1.id())
            || (item.get_catalog_id(cx)? == ItemId::MAP_PIECE_2.id()))
            || (item.get_catalog_id(cx)? == ItemId::MAP_PIECE_3.id()));
    }
    pub fn is_crest_fragment(&self, cx: &Cx, item: Item) -> Result<bool> {
        return Ok(((item.get_catalog_id(cx)? == ItemId::CREST_FRAGMENT_ONE.id())
            || (item.get_catalog_id(cx)? == ItemId::CREST_FRAGMENT_TWO.id()))
            || (item.get_catalog_id(cx)? == ItemId::CREST_FRAGMENT_THREE.id()));
    }
}
impl UseInvTrigger for InvUseOnItem {
    fn on_use_inv<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item1: Item,
        item2: Item,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if item1.get_item_status(cx)?.get_noted(cx)? || item2.get_item_status(cx)?.get_noted(cx)? {
                return Ok(());
            }
            /*
             * Dye the wig with yellow dye and get blonde wig for Prince Ali rescue Quest
             */
            if compare_items_ids(cx, item1, item2, ItemId::WOOL_WIG.id(), ItemId::YELLOWDYE.id())? {
                if (player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::YELLOWDYE.id())?))?
                    > ((-1) as i64))
                    && (player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::WOOL_WIG.id())?))?
                        > ((-1) as i64))
                {
                    player.message(cx, Some("You dye the wig blond"))?;
                    let _ = player
                        .get_carried_items(cx)?
                        .get_inventory(cx)?
                        .add(cx, Some(Item::new(cx, ItemId::BLONDE_WIG.id())?))?;
                    return Ok(());
                }
            } else if compare_items_ids(cx, item1, item2, ItemId::POT_OF_FLOUR.id(), ItemId::SWAMP_TAR.id())? {
                if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::POT_OF_FLOUR.id(), Some(false))?
                    && (player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::SWAMP_TAR.id())?))?
                        > ((-1) as i64))
                {
                    let _ =
                        player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::POT_OF_FLOUR.id())?))?;
                    let _ = player
                        .get_carried_items(cx)?
                        .get_inventory(cx)?
                        .add(cx, Some(Item::new(cx, ItemId::POT.id())?))?;
                    player.message(cx, Some("you mix the flour with the swamp tar"))?;
                    player.message(cx, Some("it mixes into a paste"))?;
                    let _ = player
                        .get_carried_items(cx)?
                        .get_inventory(cx)?
                        .add(cx, Some(Item::new(cx, ItemId::UNCOOKED_SWAMP_PASTE.id())?))?;
                    return Ok(());
                }
            } else if compare_items_ids(cx, item1, item2, ItemId::TINDERBOX.id(), ItemId::UNLIT_BLACK_CANDLE.id())? {
                if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::UNLIT_BLACK_CANDLE.id())?))?
                    > ((-1) as i64)
                {
                    player.message(cx, Some("You light the candle"))?;
                    let _ = player
                        .get_carried_items(cx)?
                        .get_inventory(cx)?
                        .add(cx, Some(Item::new(cx, ItemId::LIT_BLACK_CANDLE.id())?))?;
                    return Ok(());
                }
            } else if compare_items_ids(cx, item1, item2, ItemId::TINDERBOX.id(), ItemId::UNLIT_CANDLE.id())? {
                if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::UNLIT_CANDLE.id())?))?
                    > ((-1) as i64)
                {
                    player.message(cx, Some("You light the candle"))?;
                    let _ = player
                        .get_carried_items(cx)?
                        .get_inventory(cx)?
                        .add(cx, Some(Item::new(cx, ItemId::LIT_CANDLE.id())?))?;
                    return Ok(());
                }
            } else if compare_items_ids(cx, item1, item2, ItemId::BLAMISH_OIL.id(), ItemId::FISHING_ROD.id())? {
                if (player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::BLAMISH_OIL.id())?))?
                    > ((-1) as i64))
                    && (player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::FISHING_ROD.id())?))?
                        > ((-1) as i64))
                {
                    player.message(cx, Some("You rub the oil onto the fishing rod"))?;
                    let _ = player
                        .get_carried_items(cx)?
                        .get_inventory(cx)?
                        .add(cx, Some(Item::new(cx, ItemId::OILY_FISHING_ROD.id())?))?;
                }
                return Ok(());
            } else if compare_items_ids(cx, item1, item2, ItemId::BROKEN_GLASS.id(), ItemId::DAMP_STICKS.id())? {
                if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::DAMP_STICKS.id())?))?
                    > ((-1) as i64)
                {
                    player.message(cx, Some("you hold the glass to the sun"))?;
                    player.message(cx, Some("above the damp sticks"))?;
                    delay(cx, 2).await?;
                    player.message(cx, Some("the glass acts like a lens"))?;
                    player.message(cx, Some("and drys the sticks out"))?;
                    let _ = player
                        .get_carried_items(cx)?
                        .get_inventory(cx)?
                        .add(cx, Some(Item::new(cx, ItemId::DRY_STICKS.id())?))?;
                    return Ok(());
                }
            } else if compare_items_ids(cx, item1, item2, ItemId::MILK.id(), ItemId::CHOCOLATE_DUST.id())? {
                if (player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::MILK.id())?))? > ((-1) as i64))
                    && (player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::CHOCOLATE_DUST.id())?))?
                        > ((-1) as i64))
                {
                    player.message(cx, Some("You mix the chocolate into the bucket"))?;
                    let _ = player
                        .get_carried_items(cx)?
                        .get_inventory(cx)?
                        .add(cx, Some(Item::new(cx, ItemId::CHOCOLATY_MILK.id())?))?;
                }
                return Ok(());
            } else if compare_items_ids(cx, item1, item2, ItemId::CHOCOLATY_MILK.id(), ItemId::SNAPE_GRASS.id())? {
                if (player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::CHOCOLATY_MILK.id())?))?
                    > ((-1) as i64))
                    && (player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::SNAPE_GRASS.id())?))?
                        > ((-1) as i64))
                {
                    player.message(cx, Some("You mix the snape grass into the bucket"))?;
                    let _ = player
                        .get_carried_items(cx)?
                        .get_inventory(cx)?
                        .add(cx, Some(Item::new(cx, ItemId::HANGOVER_CURE.id())?))?;
                }
                return Ok(());
            } else if ((compare_items_ids(cx, item1, item2, ItemId::RAW_BEEF.id(), ItemId::BOWL_OF_WATER.id())?
                || compare_items_ids(cx, item1, item2, ItemId::RAW_CHICKEN.id(), ItemId::BOWL_OF_WATER.id())?)
                || compare_items_ids(cx, item1, item2, ItemId::RAW_RAT_MEAT.id(), ItemId::BOWL_OF_WATER.id())?)
                || compare_items_ids(cx, item1, item2, ItemId::RAW_BEAR_MEAT.id(), ItemId::BOWL_OF_WATER.id())?
            {
                player.player_server_message(cx, MessageType::QUEST, Some("you need to precook the meat"))?;
                return Ok(());
            } else {
                /*
                 * Combine Dyes
                 */
                if compare_items_ids(cx, item1, item2, ItemId::REDDYE.id(), ItemId::YELLOWDYE.id())? {
                    if (player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::YELLOWDYE.id())?))?
                        > ((-1) as i64))
                        && (player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::REDDYE.id())?))?
                            > ((-1) as i64))
                    {
                        let _ = player
                            .get_carried_items(cx)?
                            .get_inventory(cx)?
                            .add(cx, Some(Item::new(cx, ItemId::ORANGEDYE.id())?))?;
                        player.message(cx, Some("You mix the two dyes and make an orange dye"))?;
                        return Ok(());
                    }
                } else if compare_items_ids(cx, item1, item2, ItemId::REDDYE.id(), ItemId::BLUEDYE.id())? {
                    if (player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::BLUEDYE.id())?))?
                        > ((-1) as i64))
                        && (player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::REDDYE.id())?))?
                            > ((-1) as i64))
                    {
                        let _ = player
                            .get_carried_items(cx)?
                            .get_inventory(cx)?
                            .add(cx, Some(Item::new(cx, ItemId::PURPLEDYE.id())?))?;
                        player.message(cx, Some("You mix the two dyes and make a purple dye"))?;
                        return Ok(());
                    }
                } else if compare_items_ids(cx, item1, item2, ItemId::YELLOWDYE.id(), ItemId::BLUEDYE.id())? {
                    if (player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::BLUEDYE.id())?))?
                        > ((-1) as i64))
                        && (player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::YELLOWDYE.id())?))?
                            > ((-1) as i64))
                    {
                        let _ = player
                            .get_carried_items(cx)?
                            .get_inventory(cx)?
                            .add(cx, Some(Item::new(cx, ItemId::GREENDYE.id())?))?;
                        player.message(cx, Some("You mix the two dyes and make a green dye"))?;
                        return Ok(());
                    }
                } else if compare_items_ids(cx, item1, item2, ItemId::GOBLIN_ARMOUR.id(), ItemId::ORANGEDYE.id())? {
                    if (player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::ORANGEDYE.id())?))?
                        > ((-1) as i64))
                        && (player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new(cx, ItemId::GOBLIN_ARMOUR.id())?))?
                            > ((-1) as i64))
                    {
                        let _ = player
                            .get_carried_items(cx)?
                            .get_inventory(cx)?
                            .add(cx, Some(Item::new(cx, ItemId::ORANGE_GOBLIN_ARMOUR.id())?))?;
                        player.message(cx, Some("You dye the goblin armour Orange"))?;
                    }
                } else if compare_items_ids(cx, item1, item2, ItemId::GOBLIN_ARMOUR.id(), ItemId::BLUEDYE.id())? {
                    if (player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::BLUEDYE.id())?))?
                        > ((-1) as i64))
                        && (player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new(cx, ItemId::GOBLIN_ARMOUR.id())?))?
                            > ((-1) as i64))
                    {
                        let _ = player
                            .get_carried_items(cx)?
                            .get_inventory(cx)?
                            .add(cx, Some(Item::new(cx, ItemId::BLUE_GOBLIN_ARMOUR.id())?))?;
                        player.message(cx, Some("You dye the goblin armour blue"))?;
                    }
                } else if compare_items_ids(
                    cx,
                    item1,
                    item2,
                    ItemId::RIGHT_HALF_DRAGON_SQUARE_SHIELD.id(),
                    ItemId::LEFT_HALF_DRAGON_SQUARE_SHIELD.id(),
                )? {
                    // TODO non-kosher message: hinting to use the anvil (if kosher message is found, replace)
                    player.message(cx, Some("You need an anvil and a hammer to repair the shield"))?;
                } else if compare_items_ids(cx, item1, item2, ItemId::TOOTH_KEY_HALF.id(), ItemId::LOOP_KEY_HALF.id())?
                {
                    if (player.get_carried_items(cx)?.remove(cx, Some(item1))? > ((-1) as i64))
                        && (player.get_carried_items(cx)?.remove(cx, Some(item2))? > ((-1) as i64))
                    {
                        player.message(cx, Some("You join the two halves of the key together"))?;
                        let _ = player
                            .get_carried_items(cx)?
                            .get_inventory(cx)?
                            .add(cx, Some(Item::new_i32_i32(cx, ItemId::CRYSTAL_KEY.id(), 1)?))?;
                        if nn(&config(cx)?)?.crystal_key_gives_xp(cx)? {
                            player.inc_exp(cx, skill::crafting(cx)?.id(cx)?, 40, true)?;
                        }
                    }
                } else if self.is_map_piece(cx, item1)? && self.is_map_piece(cx, item2)? {
                    let pieces: Arr<i32> =
                        arr![ItemId::MAP_PIECE_1.id(), ItemId::MAP_PIECE_2.id(), ItemId::MAP_PIECE_3.id(),];
                    if ((player.get_carried_items(cx)?.get_inventory(cx)?.count_id_i32(cx, pieces.get(0)?)? < 1)
                        || (player.get_carried_items(cx)?.get_inventory(cx)?.count_id_i32(cx, pieces.get(1)?)? < 1))
                        || (player.get_carried_items(cx)?.get_inventory(cx)?.count_id_i32(cx, pieces.get(2)?)? < 1)
                    {
                        player.message(cx, Some("You still need one more piece of map"))?;
                    } else if player.get_carried_items(cx)?.remove_items(
                        cx,
                        &[
                            Item::new(cx, pieces.get(0)?)?,
                            Item::new(cx, pieces.get(1)?)?,
                            Item::new(cx, pieces.get(2)?)?,
                        ],
                    )? {
                        player.message(cx, Some("You put all the pieces of map together"))?;
                        let _ = player
                            .get_carried_items(cx)?
                            .get_inventory(cx)?
                            .add(cx, Some(Item::new_i32_i32(cx, ItemId::MAP.id(), 1)?))?;
                    }
                } else if self.is_crest_fragment(cx, item1)? && self.is_crest_fragment(cx, item2)? {
                    let fragments: Arr<i32> = arr![
                        ItemId::CREST_FRAGMENT_ONE.id(),
                        ItemId::CREST_FRAGMENT_TWO.id(),
                        ItemId::CREST_FRAGMENT_THREE.id(),
                    ];
                    if ((player.get_carried_items(cx)?.get_inventory(cx)?.count_id_i32(cx, fragments.get(0)?)? < 1)
                        || (player.get_carried_items(cx)?.get_inventory(cx)?.count_id_i32(cx, fragments.get(1)?)? < 1))
                        || (player.get_carried_items(cx)?.get_inventory(cx)?.count_id_i32(cx, fragments.get(2)?)? < 1)
                    {
                        player.message(cx, Some("You still need one more piece of the crest"))?;
                    } else if player.get_carried_items(cx)?.remove_items(
                        cx,
                        &[
                            Item::new(cx, fragments.get(0)?)?,
                            Item::new(cx, fragments.get(1)?)?,
                            Item::new(cx, fragments.get(2)?)?,
                        ],
                    )? {
                        player.message(cx, Some("You put all the pieces of the crest together"))?;
                        let _ = player
                            .get_carried_items(cx)?
                            .get_inventory(cx)?
                            .add(cx, Some(Item::new_i32_i32(cx, ItemId::FAMILY_CREST.id(), 1)?))?;
                    }
                }
            }
            for cd in self.cape_dye.get().to_vec() {
                if compare_items_ids(cx, item1, item2, cd.cape_id.get(), cd.dye_id.get())? {
                    // The trigger's item is still carried at the plugin's first run (design §2, U178).
                    let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, cd.cape_id.get())?))?;
                    let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, cd.dye_id.get())?))?;
                    player.message(cx, Some(&cd.message.get()))?;
                    let _ = player
                        .get_carried_items(cx)?
                        .get_inventory(cx)?
                        .add(cx, Some(Item::new(cx, cd.new_id.get())?))?;
                    player.inc_exp(cx, skill::crafting(cx)?.id(cx)?, 10, true)?;
                    return Ok(());
                }
            }
            Ok(())
        })
    }
    fn block_use_inv(&self, cx: &Cx, player: Player, inv_index: i32, item1: Item, item2: Item) -> Result<bool> {
        if compare_items_ids(cx, item1, item2, ItemId::REDDYE.id(), ItemId::YELLOWDYE.id())? {
            return Ok(player.get_world(cx)?.can_yield(cx, Item::new(cx, ItemId::ORANGEDYE.id())?)?);
        } else if compare_items_ids(cx, item1, item2, ItemId::REDDYE.id(), ItemId::BLUEDYE.id())? {
            return Ok(player.get_world(cx)?.can_yield(cx, Item::new(cx, ItemId::PURPLEDYE.id())?)?);
        } else if compare_items_ids(cx, item1, item2, ItemId::YELLOWDYE.id(), ItemId::BLUEDYE.id())? {
            return Ok(player.get_world(cx)?.can_yield(cx, Item::new(cx, ItemId::GREENDYE.id())?)?);
        } else if compare_items_ids(cx, item1, item2, ItemId::GOBLIN_ARMOUR.id(), ItemId::ORANGEDYE.id())? {
            return Ok(true);
        } else if compare_items_ids(cx, item1, item2, ItemId::GOBLIN_ARMOUR.id(), ItemId::BLUEDYE.id())? {
            return Ok(true);
        } else if compare_items_ids(cx, item1, item2, ItemId::POT_OF_FLOUR.id(), ItemId::SWAMP_TAR.id())? {
            return Ok(true);
        } else if compare_items_ids(cx, item1, item2, ItemId::TINDERBOX.id(), ItemId::UNLIT_BLACK_CANDLE.id())? {
            return Ok(true);
        } else if compare_items_ids(cx, item1, item2, ItemId::TINDERBOX.id(), ItemId::UNLIT_CANDLE.id())? {
            return Ok(true);
        } else if compare_items_ids(cx, item1, item2, ItemId::BLAMISH_OIL.id(), ItemId::FISHING_ROD.id())? {
            return Ok(true);
        } else if compare_items_ids(cx, item1, item2, ItemId::BROKEN_GLASS.id(), ItemId::DAMP_STICKS.id())? {
            return Ok(true);
        } else if compare_items_ids(cx, item1, item2, ItemId::MILK.id(), ItemId::CHOCOLATE_DUST.id())? {
            return Ok(true);
        } else if compare_items_ids(cx, item1, item2, ItemId::CHOCOLATY_MILK.id(), ItemId::SNAPE_GRASS.id())? {
            return Ok(true);
        } else if ((compare_items_ids(cx, item1, item2, ItemId::RAW_BEEF.id(), ItemId::BOWL_OF_WATER.id())?
            || compare_items_ids(cx, item1, item2, ItemId::RAW_CHICKEN.id(), ItemId::BOWL_OF_WATER.id())?)
            || compare_items_ids(cx, item1, item2, ItemId::RAW_RAT_MEAT.id(), ItemId::BOWL_OF_WATER.id())?)
            || compare_items_ids(cx, item1, item2, ItemId::RAW_BEAR_MEAT.id(), ItemId::BOWL_OF_WATER.id())?
        {
            return Ok(true);
        } else {
            /*
             * prince ali rescue dye wig and yellow die to blond wig
             */
            if compare_items_ids(cx, item1, item2, ItemId::WOOL_WIG.id(), ItemId::YELLOWDYE.id())? {
                return Ok(true);
            } else {
                /*
                 * assembles: key halves, map pieces, and crest fragments
                 * cannot be assembled directly: dragon square shield halves, however does hint player
                 */
                if compare_items_ids(cx, item1, item2, ItemId::TOOTH_KEY_HALF.id(), ItemId::LOOP_KEY_HALF.id())? {
                    return Ok(true);
                } else if (compare_items_ids(cx, item1, item2, ItemId::MAP_PIECE_1.id(), ItemId::MAP_PIECE_2.id())?
                    || compare_items_ids(cx, item1, item2, ItemId::MAP_PIECE_1.id(), ItemId::MAP_PIECE_3.id())?)
                    || compare_items_ids(cx, item1, item2, ItemId::MAP_PIECE_2.id(), ItemId::MAP_PIECE_3.id())?
                {
                    return Ok(true);
                } else if (compare_items_ids(
                    cx,
                    item1,
                    item2,
                    ItemId::CREST_FRAGMENT_ONE.id(),
                    ItemId::CREST_FRAGMENT_TWO.id(),
                )? || compare_items_ids(
                    cx,
                    item1,
                    item2,
                    ItemId::CREST_FRAGMENT_ONE.id(),
                    ItemId::CREST_FRAGMENT_THREE.id(),
                )?) || compare_items_ids(
                    cx,
                    item1,
                    item2,
                    ItemId::CREST_FRAGMENT_TWO.id(),
                    ItemId::CREST_FRAGMENT_THREE.id(),
                )? {
                    return Ok(true);
                } else if compare_items_ids(
                    cx,
                    item1,
                    item2,
                    ItemId::RIGHT_HALF_DRAGON_SQUARE_SHIELD.id(),
                    ItemId::LEFT_HALF_DRAGON_SQUARE_SHIELD.id(),
                )? {
                    return Ok(true);
                }
            }
        }
        if !player.get_world(cx)?.get_server(cx)?.get_config(cx)?.cant_dye_capes(cx)? {
            for cd in self.cape_dye.get().to_vec() {
                if compare_items_ids(cx, item1, item2, cd.cape_id.get(), cd.dye_id.get())? {
                    return Ok(player.get_world(cx)?.can_yield(cx, Item::new(cx, cd.new_id.get())?)?);
                }
            }
        }
        return Ok(false);
    }
}
pub struct CapeDye {
    me: Weak<CapeDye>,
    pub cape_id: Field<i32>,
    pub dye_id: Field<i32>,
    pub new_id: Field<i32>,
    pub message: Field<String>,
}
impl CapeDye {
    pub fn new(cx: &Cx, cape_id: i32, dye_id: i32, new_id: i32, message: String) -> Result<Rc<CapeDye>> {
        #[allow(unused_mut)]
        let mut this_cape_id: i32 = 0;
        #[allow(unused_mut)]
        let mut this_dye_id: i32 = 0;
        #[allow(unused_mut)]
        let mut this_new_id: i32 = 0;
        #[allow(unused_mut)]
        let mut this_message: String;
        this_cape_id = cape_id;
        this_dye_id = dye_id;
        this_new_id = new_id;
        this_message = message.clone();
        Ok(Rc::new_cyclic(|me| CapeDye {
            me: me.clone(),
            cape_id: Field::new(this_cape_id),
            dye_id: Field::new(this_dye_id),
            new_id: Field::new(this_new_id),
            message: Field::new(this_message),
        }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<CapeDye> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
