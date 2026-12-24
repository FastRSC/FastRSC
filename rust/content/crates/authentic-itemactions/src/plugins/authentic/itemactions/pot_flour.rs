// Translated from fastrsc/content/plugins/authentic/itemactions/PotFlour.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::content::enchanted_crowns;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::ground_item::GroundItem;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::triggers::take_obj_trigger::TakeObjTrigger;
use fastrsc_content_api::api::plugins::triggers::use_obj_trigger::UseObjTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct PotFlour {
    me: Weak<PotFlour>,
}
impl PotFlour {
    pub fn new(cx: &Cx) -> Result<Rc<PotFlour>> {
        Ok(Rc::new_cyclic(|me| PotFlour { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<PotFlour> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn take_flour(&self, cx: &Cx, player: Player, item: GroundItem) -> Result<()> {
        if nn(&item.get_location(cx)?)?.from_hopper(cx)?
            && enchanted_crowns::should_activate(cx, player, ItemId::CROWN_OF_DEW)?
        {
            let dough_opt: i32 = if player.get_cache(cx)?.has_key(cx, Some("dough_conf"))? {
                player.get_cache(cx)?.get_int(cx, "dough_conf")?
            } else {
                data_conversions::random(cx, 0, 3)?
            };
            player.player_server_message(cx, MessageType::QUEST, Some("Your crown shines and the flour humidifies"))?;
            player.player_server_message(cx, MessageType::QUEST, Some("into some usable dough"))?;
            player.get_world(cx)?.unregister_item(cx, Some(item))?;
            let mut dough_id: i32 = 0;
            match dough_opt {
                1 => {
                    dough_id = ItemId::PASTRY_DOUGH.id();
                }
                2 => {
                    dough_id = ItemId::PIZZA_BASE.id();
                }
                3 => {
                    dough_id = ItemId::UNCOOKED_PITTA_BREAD.id();
                }
                _ => {
                    dough_id = ItemId::BREAD_DOUGH.id();
                }
            }
            let _ = player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(Item::new(cx, dough_id)?))?;
            let _ = player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(Item::new(cx, ItemId::POT.id())?))?;
            enchanted_crowns::use_charge(cx, player, ItemId::CROWN_OF_DEW)?;
        } else {
            player.message(cx, Some("You put the flour in the pot"))?;
            player.get_world(cx)?.unregister_item(cx, Some(item))?;
            let _ = player
                .get_carried_items(cx)?
                .get_inventory(cx)?
                .add(cx, Some(Item::new(cx, ItemId::POT_OF_FLOUR.id())?))?;
        }
        Ok(())
    }
}
impl TakeObjTrigger for PotFlour {
    fn block_take_obj(&self, cx: &Cx, player: Player, item: GroundItem) -> Result<bool> {
        return Ok(item.get_id(cx)? == ItemId::FLOUR.id());
    }
    fn on_take_obj<'a>(&'a self, cx: &'a Cx, player: Player, item: GroundItem) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if item.get_id(cx)? == ItemId::FLOUR.id() {
                if player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::POT.id())? {
                    if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::POT.id())?))?
                        == ((-1) as i64)
                    {
                        return Ok(());
                    }
                    self.take_flour(cx, player, item)?;
                } else {
                    player.message(cx, Some("I can't pick it up!"))?;
                    player.message(cx, Some("I need a pot to hold it in"))?;
                }
            }
            Ok(())
        })
    }
}
impl UseObjTrigger for PotFlour {
    fn block_use_obj(&self, cx: &Cx, player: Player, item: GroundItem, my_item: Item) -> Result<bool> {
        return Ok((item.get_id(cx)? == ItemId::FLOUR.id()) && (my_item.get_catalog_id(cx)? == ItemId::POT.id()));
    }
    fn on_use_obj<'a>(&'a self, cx: &'a Cx, player: Player, item: GroundItem, my_item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if my_item.get_catalog_id(cx)? == ItemId::POT.id() {
                if player.get_carried_items(cx)?.remove(cx, Some(my_item))? < 0 {
                    return Ok(());
                }
                self.take_flour(cx, player, item)?;
                return Ok(());
            }
            Ok(())
        })
    }
}
