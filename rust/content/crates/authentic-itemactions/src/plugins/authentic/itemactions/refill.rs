// Translated from fastrsc/content/plugins/authentic/itemactions/Refill.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifinterrupted;
use fastrsc_content_api::api::plugins::functions::in_array;
use fastrsc_content_api::api::plugins::functions::isbatchcomplete;
use fastrsc_content_api::api::plugins::functions::startbatch;
use fastrsc_content_api::api::plugins::functions::thinkbubble;
use fastrsc_content_api::api::plugins::functions::updatebatch;
use fastrsc_content_api::api::plugins::triggers::use_loc_trigger::UseLocTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct Refill {
    me: Weak<Refill>,
    pub valid_objects_well: Field<Arr<i32>>,
    pub valid_objects_other: Field<Arr<i32>>,
    pub refillable: Field<Arr<i32>>,
    pub refilled: Field<Arr<i32>>,
}
impl Refill {
    pub fn new(cx: &Cx) -> Result<Rc<Refill>> {
        #[allow(unused_mut)]
        let mut this_valid_objects_well: Arr<i32> = arr![2, 466, 814,];
        #[allow(unused_mut)]
        let mut this_valid_objects_other: Arr<i32> = arr![48, 26, 86, 1130,];
        #[allow(unused_mut)]
        let mut this_refillable: Arr<i32> = arr![
            ItemId::BUCKET.id(),
            ItemId::JUG.id(),
            ItemId::BOWL.id(),
            ItemId::EMPTY_VIAL.id(),
            ItemId::EMPTY_WATERING_CAN.id(),
        ];
        #[allow(unused_mut)]
        let mut this_refilled: Arr<i32> = arr![
            ItemId::BUCKET_OF_WATER.id(),
            ItemId::JUG_OF_WATER.id(),
            ItemId::BOWL_OF_WATER.id(),
            ItemId::VIAL.id(),
            ItemId::WATERING_CAN.id(),
        ];
        Ok(Rc::new_cyclic(|me| Refill {
            me: me.clone(),
            valid_objects_well: Field::new(this_valid_objects_well),
            valid_objects_other: Field::new(this_valid_objects_other),
            refillable: Field::new(this_refillable),
            refilled: Field::new(this_refilled),
        }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Refill> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn get_fill_string(&self, cx: &Cx, player: Player, obj: GameObject, item: Item) -> Result<String> {
        return Ok(format!(
            "You fill the {} from the {}",
            fastrsc_java::string::to_lower_case(&nn(&item.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?),
            fastrsc_java::string::to_lower_case(&nn(&nn(&obj.get_game_object_def(cx)?)?.get_name(cx)?)?)
        ));
    }
    pub async fn batch_refill(
        &self,
        cx: &Cx,
        player: Player,
        mut item: Option<Item>,
        refilled_id: i32,
        fill_string: String,
    ) -> Result<()> {
        item = player.get_carried_items(cx)?.get_inventory(cx)?.get(
            cx,
            player.get_carried_items(cx)?.get_inventory(cx)?.get_last_index_by_id(
                cx,
                nn(&item)?.get_catalog_id(cx)?,
                Some(false),
            )?,
        )?;
        if item.is_none() {
            return Ok(());
        }
        thinkbubble(cx, item)?;
        player.play_sound(cx, "filljug")?;
        player.message(cx, Some(&fill_string))?;
        let _ = player.get_carried_items(cx)?.remove(cx, item)?;
        give(cx, Some(player), refilled_id, 1)?;
        delay_none(cx).await?;
        updatebatch(cx)?;
        if (!ifinterrupted(cx)?) && (!isbatchcomplete(cx)?) {
            Box::pin(self.batch_refill(cx, player, item, refilled_id, fill_string.clone())).await?;
        }
        Ok(())
    }
}
impl UseLocTrigger for Refill {
    fn block_use_loc(&self, cx: &Cx, player: Player, obj: GameObject, item: Item) -> Result<bool> {
        return Ok((!item.get_noted(cx)?)
            && ((in_array(cx, obj.get_id(cx)?, Some(self.valid_objects_other.get()))?
                && in_array(cx, item.get_catalog_id(cx)?, Some(self.refillable.get()))?)
                || (in_array(cx, obj.get_id(cx)?, Some(self.valid_objects_well.get()))?
                    && (item.get_catalog_id(cx)? == ItemId::BUCKET.id()))));
    }
    fn on_use_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            {
                let mut i: i32 = 0;
                while i < self.refillable.get().len() {
                    if self.refillable.get().get(i)? == item.get_catalog_id(cx)? {
                        let item_id: i32 = item.get_catalog_id(cx)?;
                        let refilled_id: i32 = self.refilled.get().get(i)?;
                        let mut repeat: i32 = 1;
                        if nn(&config(cx)?)?.batch_progression(cx)? {
                            repeat =
                                player.get_carried_items(cx)?.get_inventory(cx)?.count_id(cx, item_id, Some(false))?;
                        }
                        startbatch(cx, repeat)?;
                        self.batch_refill(
                            cx,
                            player,
                            Some(item),
                            refilled_id,
                            self.get_fill_string(cx, player, obj, item)?,
                        )
                        .await?;
                        break;
                    }
                    i += 1;
                }
            }
            Ok(())
        })
    }
}
