// Translated from fastrsc/content/plugins/custom/itemactions/LeatherTanning.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::scenery_id::SceneryId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::can_receive;
use fastrsc_content_api::api::plugins::functions::compare_items_ids;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::ifheld;
use fastrsc_content_api::api::plugins::functions::ifinterrupted;
use fastrsc_content_api::api::plugins::functions::isbatchcomplete;
use fastrsc_content_api::api::plugins::functions::startbatch;
use fastrsc_content_api::api::plugins::functions::thinkbubble;
use fastrsc_content_api::api::plugins::functions::updatebatch;
use fastrsc_content_api::api::plugins::triggers::use_inv_trigger::UseInvTrigger;
use fastrsc_content_api::api::plugins::triggers::use_loc_trigger::UseLocTrigger;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct LeatherTanning {
    me: Weak<LeatherTanning>,
    pub raw_meat_list: Field<Arr<i32>>,
    pub lean_meat_list: Field<Arr<i32>>,
    pub furnace_list: Field<Arr<i32>>,
    pub range_list: Field<Arr<i32>>,
}
impl LeatherTanning {
    pub fn new(cx: &Cx) -> Result<Rc<LeatherTanning>> {
        #[allow(unused_mut)]
        let mut this_raw_meat_list: Arr<i32> =
            arr![ItemId::RAW_BEEF.id(), ItemId::RAW_BEAR_MEAT.id(), ItemId::RAW_RAT_MEAT.id(),];
        #[allow(unused_mut)]
        let mut this_lean_meat_list: Arr<i32> = arr![
            ItemId::RAW_CHICKEN.id(),
            ItemId::LEAN_BEEF.id(),
            ItemId::LEAN_BEAR_MEAT.id(),
            ItemId::LEAN_RAT_MEAT.id(),
        ];
        #[allow(unused_mut)]
        let mut this_furnace_list: Arr<i32> = arr![
            SceneryId::FURNACE.id(),
            SceneryId::FURNACE_UNDERGROUND_PASS.id(),
            SceneryId::POTTERY_OVEN.id(),
            SceneryId::LAVA_FORGE.id(),
        ];
        #[allow(unused_mut)]
        let mut this_range_list: Arr<i32> = arr![
            SceneryId::RANGE.id(),
            SceneryId::COOKS_RANGE.id(),
            SceneryId::RANGE_CARNILLEAN.id(),
            SceneryId::RANGE_TUTORIAL_ISLAND.id(),
        ];
        Ok(Rc::new_cyclic(|me| LeatherTanning {
            me: me.clone(),
            raw_meat_list: Field::new(this_raw_meat_list),
            lean_meat_list: Field::new(this_lean_meat_list),
            furnace_list: Field::new(this_furnace_list),
            range_list: Field::new(this_range_list),
        }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<LeatherTanning> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn check_treated_hide_on_fire(&self, cx: &Cx, obj: GameObject, item: Item, player: Player) -> Result<bool> {
        // Check that the treated hide isn't noted
        if item.get_item_status(cx)?.get_noted(cx)? {
            return Ok(false);
        }
        let is_fire: bool = (obj.get_id(cx)? == SceneryId::FIRE.id()) || (obj.get_id(cx)? == SceneryId::FIREPLACE.id());
        let is_treated_hide: bool = item.get_catalog_id(cx)? == ItemId::TREATED_HIDE.id();
        if (!is_fire) || (!is_treated_hide) {
            return Ok(false);
        }
        // Check that the player is within range of the Fire
        return Ok(player.within_range(cx, obj, 1)?);
    }
    pub async fn begin_tanning_hide(&self, cx: &Cx, item: Item, player: Player) -> Result<()> {
        if self.check_fatigue(cx, player)? {
            return Ok(());
        }
        let treated_hide: Option<Item> = player.get_carried_items(cx)?.get_inventory(cx)?.get(
            cx,
            player.get_carried_items(cx)?.get_inventory(cx)?.get_last_index_by_id(
                cx,
                item.get_catalog_id(cx)?,
                Some(false),
            )?,
        )?;
        if treated_hide.is_none() {
            return Ok(());
        }
        let mut repeat: i32 = 1;
        if player.get_config(cx)?.batch_progression(cx)? {
            repeat = player.get_carried_items(cx)?.get_inventory(cx)?.count_id(
                cx,
                nn(&treated_hide)?.get_catalog_id(cx)?,
                Some(false),
            )?;
        }
        startbatch(cx, repeat)?;
        self.batch_tanning_hide(cx, treated_hide, player).await?;
        Ok(())
    }
    pub async fn batch_tanning_hide(&self, cx: &Cx, hide: Option<Item>, player: Player) -> Result<()> {
        let item: Option<Item> = player.get_carried_items(cx)?.get_inventory(cx)?.get(
            cx,
            player.get_carried_items(cx)?.get_inventory(cx)?.get_last_index_by_id(
                cx,
                nn(&hide)?.get_catalog_id(cx)?,
                Some(false),
            )?,
        )?;
        if item.is_none() {
            return Ok(());
        }
        let _ = player.get_carried_items(cx)?.remove(cx, item)?;
        thinkbubble(cx, item)?;
        let _ = player.get_carried_items(cx)?.remove(cx, item)?;
        player.player_server_message(cx, MessageType::QUEST, Some("You let the treated hide dry in the fire"))?;
        delay(cx, 3).await?;
        let _ = player
            .get_carried_items(cx)?
            .get_inventory(cx)?
            .add(cx, Some(Item::new_i32_i32(cx, ItemId::LEATHER.id(), 1)?))?;
        player.inc_exp(cx, skill::crafting(cx)?.id(cx)?, 25, true)?;
        updatebatch(cx)?;
        if (!ifinterrupted(cx)?) && (!isbatchcomplete(cx)?) {
            delay_none(cx).await?;
            Box::pin(self.batch_tanning_hide(cx, item, player)).await?;
        }
        Ok(())
    }
    pub async fn make_treated_hide(&self, cx: &Cx, player: Player, hide: Item) -> Result<()> {
        if hide.get_catalog_id(cx)? != ItemId::COW_HIDE.id() {
            player.message(cx, Some("Nothing interesting happens"))?;
            return Ok(());
        }
        if player.get_carried_items(cx)?.get_inventory(cx)?.count_id(cx, ItemId::ANIMAL_FAT.id(), Some(false))? < 1 {
            player.message(cx, Some("You need some animal fat to treat the hide"))?;
            return Ok(());
        }
        let mut repeat: i32 = 1;
        if player.get_config(cx)?.batch_progression(cx)? {
            repeat = player
                .get_carried_items(cx)?
                .get_inventory(cx)?
                .count_id(cx, hide.get_catalog_id(cx)?, Some(false))?
                .min(player.get_carried_items(cx)?.get_inventory(cx)?.count_id(
                    cx,
                    ItemId::ANIMAL_FAT.id(),
                    Some(false),
                )?);
        }
        startbatch(cx, repeat)?;
        self.batch_treated_hide(cx, player, hide).await?;
        Ok(())
    }
    pub async fn batch_treated_hide(&self, cx: &Cx, player: Player, hide: Item) -> Result<()> {
        // Check for animal fat again
        if player.get_carried_items(cx)?.get_inventory(cx)?.count_id(cx, ItemId::ANIMAL_FAT.id(), Some(false))? < 1 {
            player.message(cx, Some("You need some animal fat to treat the hide"))?;
            return Ok(());
        }
        // Resulting item
        let treated_hide: Item = Item::new_i32_i32(cx, ItemId::TREATED_HIDE.id(), 1)?;
        // Make sure player can receive the result
        if !can_receive(cx, player, treated_hide)? {
            player.message(cx, Some("Your client does not support the desired object"))?;
            return Ok(());
        }
        // Fatigue check
        if self.check_fatigue(cx, player)? {
            return Ok(());
        }
        // Get the hide in their inventory
        let item: Option<Item> = player.get_carried_items(cx)?.get_inventory(cx)?.get(
            cx,
            player.get_carried_items(cx)?.get_inventory(cx)?.get_last_index_by_id(
                cx,
                hide.get_catalog_id(cx)?,
                Some(false),
            )?,
        )?;
        if item.is_none() {
            return Ok(());
        }
        let _ = player.get_carried_items(cx)?.remove(cx, item)?;
        delay_none(cx).await?;
        // The fat may be gone by the end of the wait, the hide goes back, a deliberate deviation (design §2, U179).
        if !ifheld(cx, player, ItemId::ANIMAL_FAT.id(), 1)? {
            let _ = player
                .get_carried_items(cx)?
                .get_inventory(cx)?
                .add(cx, Some(Item::new(cx, nn(&item)?.get_catalog_id(cx)?)?))?;
            return Ok(());
        }
        player.message(cx, Some("You beat the animal fat into the hide"))?;
        let _ = player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(treated_hide))?;
        let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::ANIMAL_FAT.id())?))?;
        player.inc_exp(cx, skill::crafting(cx)?.id(cx)?, 10, true)?;
        updatebatch(cx)?;
        if (!ifinterrupted(cx)?) && (!isbatchcomplete(cx)?) {
            delay_none(cx).await?;
            Box::pin(self.batch_treated_hide(cx, player, hide)).await?;
        }
        Ok(())
    }
    pub fn trim_fat_off_lean_meat(&self, cx: &Cx, player: Player, item: Item) -> Result<()> {
        player.message(cx, Some("This meat is too lean to trim any fat off"))?;
        Ok(())
    }
    pub async fn trim_fat_off_meat(&self, cx: &Cx, player: Player, item: Item) -> Result<()> {
        let mut repeat: i32 = 1;
        if player.get_config(cx)?.batch_progression(cx)? {
            repeat =
                player.get_carried_items(cx)?.get_inventory(cx)?.count_id(cx, item.get_catalog_id(cx)?, Some(false))?;
        }
        startbatch(cx, repeat)?;
        if (!ifinterrupted(cx)?) && (!isbatchcomplete(cx)?) {
            delay_none(cx).await?;
            self.batch_trim_fat(cx, player, item).await?;
        }
        Ok(())
    }
    pub async fn batch_trim_fat(&self, cx: &Cx, player: Player, item: Item) -> Result<()> {
        let item_id: i32 = item.get_catalog_id(cx)?;
        let animal_fat: Item = Item::new_i32_i32(cx, ItemId::ANIMAL_FAT.id(), 1)?;
        // Resulting meat
        let mut lean_meat: Item;
        if item_id == ItemId::RAW_BEEF.id() {
            lean_meat = Item::new_i32_i32(cx, ItemId::LEAN_BEEF.id(), 1)?;
        } else if item_id == ItemId::RAW_BEAR_MEAT.id() {
            lean_meat = Item::new_i32_i32(cx, ItemId::LEAN_BEAR_MEAT.id(), 1)?;
        } else if item_id == ItemId::RAW_RAT_MEAT.id() {
            lean_meat = Item::new_i32_i32(cx, ItemId::LEAN_RAT_MEAT.id(), 1)?;
        } else {
            return Ok(());
        }
        // Make sure player can receive the results
        if (!can_receive(cx, player, lean_meat)?) || (!can_receive(cx, player, animal_fat)?) {
            player.message(cx, Some("Your client does not support the desired object"))?;
            return Ok(());
        }
        // Get the raw meat in their inventory
        let meat: Option<Item> = player.get_carried_items(cx)?.get_inventory(cx)?.get(
            cx,
            player.get_carried_items(cx)?.get_inventory(cx)?.get_last_index_by_id(
                cx,
                item.get_catalog_id(cx)?,
                Some(false),
            )?,
        )?;
        if meat.is_none() {
            return Ok(());
        }
        let _ = player.get_carried_items(cx)?.remove(cx, meat)?;
        delay_none(cx).await?;
        player.message(cx, Some("You carefully trim the fat off the meat"))?;
        let _ = player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(animal_fat))?;
        let _ = player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(lean_meat))?;
        updatebatch(cx)?;
        if (!ifinterrupted(cx)?) && (!isbatchcomplete(cx)?) {
            delay_none(cx).await?;
            Box::pin(self.batch_trim_fat(cx, player, item)).await?;
        }
        Ok(())
    }
    pub fn check_fatigue(&self, cx: &Cx, player: Player) -> Result<bool> {
        if (player.get_config(cx)?.want_fatigue(cx)? && (player.get_config(cx)?.stop_skilling_fatigued(cx)? >= 2))
            && (player.get_fatigue(cx)? >= player.max_fatigue(cx)?)
        {
            player.message(cx, Some("You are too tired to craft"))?;
            return Ok(true);
        }
        return Ok(false);
    }
}
impl UseInvTrigger for LeatherTanning {
    fn on_use_inv<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item1: Item,
        item2: Item,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            // Using a hammer on some cow hide -> check for animal fat -> consume the animal fat, replace the cow hide with treated hide
            let item1_id: i32 = item1.get_catalog_id(cx)?;
            let item2_id: i32 = item2.get_catalog_id(cx)?;
            let has_hammer: bool =
                player.get_carried_items(cx)?.get_inventory(cx)?.contains(cx, Item::new(cx, ItemId::HAMMER.id())?)?;
            if (item1_id == ItemId::HAMMER.id()) && (item2_id == ItemId::COW_HIDE.id()) {
                self.make_treated_hide(cx, player, item2).await?;
            } else if (item2_id == ItemId::HAMMER.id()) && (item1_id == ItemId::COW_HIDE.id()) {
                self.make_treated_hide(cx, player, item1).await?;
            } else if (item1_id == ItemId::KNIFE.id())
                && stream::any_match(self.raw_meat_list.get().to_vec(), |x: i32| -> Result<_> { Ok(x == item2_id) })?
            {
                self.trim_fat_off_meat(cx, player, item2).await?;
            } else if (item2_id == ItemId::KNIFE.id())
                && stream::any_match(self.raw_meat_list.get().to_vec(), |x: i32| -> Result<_> { Ok(x == item1_id) })?
            {
                self.trim_fat_off_meat(cx, player, item1).await?;
            } else if (item1_id == ItemId::KNIFE.id())
                && stream::any_match(self.lean_meat_list.get().to_vec(), |x: i32| -> Result<_> { Ok(x == item2_id) })?
            {
                self.trim_fat_off_lean_meat(cx, player, item2)?;
            } else if (item2_id == ItemId::KNIFE.id())
                && stream::any_match(self.lean_meat_list.get().to_vec(), |x: i32| -> Result<_> { Ok(x == item1_id) })?
            {
                self.trim_fat_off_lean_meat(cx, player, item1)?;
            } else if ((item1_id == ItemId::ANIMAL_FAT.id()) && (item2_id == ItemId::COW_HIDE.id())) && has_hammer {
                self.make_treated_hide(cx, player, item2).await?;
            } else if ((item2_id == ItemId::ANIMAL_FAT.id()) && (item1_id == ItemId::COW_HIDE.id())) && has_hammer {
                self.make_treated_hide(cx, player, item1).await?;
            } else if ((item1_id == ItemId::ANIMAL_FAT.id()) && (item2_id == ItemId::COW_HIDE.id())) && (!has_hammer) {
                player.message(cx, Some("you need a hammer to do that"))?;
            } else if ((item2_id == ItemId::ANIMAL_FAT.id()) && (item1_id == ItemId::COW_HIDE.id())) && (!has_hammer) {
                player.message(cx, Some("you need a hammer to do that"))?;
            } else if (item1_id == ItemId::HAMMER.id()) && (item2_id == ItemId::ANIMAL_FAT.id()) {
                let _ = player.get_carried_items(cx)?.remove(cx, Some(item2))?;
                player.message(cx, Some("you smash the animal fat, sending it everywhere. yuck"))?;
            } else if (item2_id == ItemId::HAMMER.id()) && (item1_id == ItemId::ANIMAL_FAT.id()) {
                let _ = player.get_carried_items(cx)?.remove(cx, Some(item1))?;
                player.message(cx, Some("you smash the animal fat, sending it everywhere. yuck"))?;
            }
            Ok(())
        })
    }
    fn block_use_inv(&self, cx: &Cx, player: Player, inv_index: i32, item1: Item, item2: Item) -> Result<bool> {
        if !player.get_config(cx)?.want_custom_leather(cx)? {
            return Ok(false);
        }
        let item1_id: i32 = item1.get_catalog_id(cx)?;
        let item2_id: i32 = item2.get_catalog_id(cx)?;
        if compare_items_ids(cx, item1, item2, ItemId::COW_HIDE.id(), ItemId::HAMMER.id())? {
            return Ok(true);
        } else if compare_items_ids(cx, item1, item2, ItemId::COW_HIDE.id(), ItemId::ANIMAL_FAT.id())? {
            return Ok(true);
        } else if compare_items_ids(cx, item1, item2, ItemId::HAMMER.id(), ItemId::ANIMAL_FAT.id())? {
            return Ok(true);
        } else if (item1_id == ItemId::KNIFE.id())
            && stream::any_match(self.raw_meat_list.get().to_vec(), |x: i32| -> Result<_> { Ok(x == item2_id) })?
        {
            return Ok(true);
        } else if (item2_id == ItemId::KNIFE.id())
            && stream::any_match(self.raw_meat_list.get().to_vec(), |x: i32| -> Result<_> { Ok(x == item1_id) })?
        {
            return Ok(true);
        } else if (item1_id == ItemId::KNIFE.id())
            && stream::any_match(self.lean_meat_list.get().to_vec(), |x: i32| -> Result<_> { Ok(x == item2_id) })?
        {
            return Ok(true);
        } else if (item2_id == ItemId::KNIFE.id())
            && stream::any_match(self.lean_meat_list.get().to_vec(), |x: i32| -> Result<_> { Ok(x == item1_id) })?
        {
            return Ok(true);
        }
        return Ok(false);
    }
}
impl UseLocTrigger for LeatherTanning {
    fn on_use_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            // Using the treated hide on a fire -> consume the treated hide, replace with leather
            if (item.get_catalog_id(cx)? == ItemId::TREATED_HIDE.id())
                && stream::any_match(self.furnace_list.get().to_vec(), |x: i32| -> Result<_> {
                    Ok(x == obj.get_id(cx)?)
                })?
            {
                player.message(cx, Some("the furnace is too hot and will damage the hide"))?;
                player.message(cx, Some("a fire would be best to dry it"))?;
                return Ok(());
            }
            if (item.get_catalog_id(cx)? == ItemId::TREATED_HIDE.id())
                && stream::any_match(self.range_list.get().to_vec(), |x: i32| -> Result<_> {
                    Ok(x == obj.get_id(cx)?)
                })?
            {
                player.message(cx, Some("the range is too hot and will damage the hide"))?;
                player.message(cx, Some("a fire would be best to dry it"))?;
                return Ok(());
            }
            if !self.check_treated_hide_on_fire(cx, obj, item, player)? {
                return Ok(());
            }
            self.begin_tanning_hide(cx, item, player).await?;
            Ok(())
        })
    }
    fn block_use_loc(&self, cx: &Cx, player: Player, obj: GameObject, item: Item) -> Result<bool> {
        if (item.get_catalog_id(cx)? == ItemId::TREATED_HIDE.id())
            && stream::any_match(self.range_list.get().to_vec(), |x: i32| -> Result<_> { Ok(x == obj.get_id(cx)?) })?
        {
            return Ok(true);
        }
        if (item.get_catalog_id(cx)? == ItemId::TREATED_HIDE.id())
            && stream::any_match(self.furnace_list.get().to_vec(), |x: i32| -> Result<_> { Ok(x == obj.get_id(cx)?) })?
        {
            return Ok(true);
        }
        return Ok(self.check_treated_hide_on_fire(cx, obj, item, player)?);
    }
}
