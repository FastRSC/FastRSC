// Translated from fastrsc/content/plugins/authentic/quests/members/legendsquest/mechanism/LegendsQuestOnDrop.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::addobject_world_i32_i32_i32_i32;
use fastrsc_content_api::api::plugins::functions::in_array_object_objects;
use fastrsc_content_api::api::plugins::triggers::drop_obj_trigger::DropObjTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct LegendsQuestOnDrop {
    me: Weak<LegendsQuestOnDrop>,
}
impl LegendsQuestOnDrop {
    pub fn new(cx: &Cx) -> Result<Rc<LegendsQuestOnDrop>> {
        Ok(Rc::new_cyclic(|me| LegendsQuestOnDrop { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<LegendsQuestOnDrop> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl DropObjTrigger for LegendsQuestOnDrop {
    fn block_drop_obj(
        &self,
        cx: &Cx,
        player: Player,
        inv_index: i32,
        item: Item,
        from_inventory: bool,
    ) -> Result<bool> {
        return Ok(in_array_object_objects(
            cx,
            Obj::from(item.get_catalog_id(cx)?),
            &[
                Obj::from(ItemId::A_CHUNK_OF_CRYSTAL.id()),
                Obj::from(ItemId::A_LUMP_OF_CRYSTAL.id()),
                Obj::from(ItemId::A_HUNK_OF_CRYSTAL.id()),
                Obj::from(ItemId::A_RED_CRYSTAL.id()),
                Obj::from(ItemId::A_GLOWING_RED_CRYSTAL.id()),
                Obj::from(ItemId::BLESSED_GOLDEN_BOWL_WITH_PURE_WATER.id()),
                Obj::from(ItemId::BLESSED_GOLDEN_BOWL_WITH_PLAIN_WATER.id()),
                Obj::from(ItemId::GOLDEN_BOWL_WITH_PURE_WATER.id()),
                Obj::from(ItemId::GOLDEN_BOWL_WITH_PLAIN_WATER.id()),
            ],
        )?);
    }
    fn on_drop_obj<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item: Item,
        from_inventory: bool,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (item.get_catalog_id(cx)? == ItemId::BLESSED_GOLDEN_BOWL_WITH_PURE_WATER.id())
                || (item.get_catalog_id(cx)? == ItemId::BLESSED_GOLDEN_BOWL_WITH_PLAIN_WATER.id())
            {
                // The bowl may be gone before the drop runs, a deliberate deviation (design §2, U179).
                if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, item.get_catalog_id(cx)?)?))?
                    == ((-1) as i64)
                {
                    return Ok(());
                }
                player.message(cx, Some("You drop the bowl on the floor and the water spills out everywhere."))?;
                addobject_world_i32_i32_i32_i32(
                    cx,
                    player.get_world(cx)?,
                    ItemId::BLESSED_GOLDEN_BOWL.id(),
                    1,
                    player.get_x(cx)?,
                    player.get_y(cx)?,
                )?;
            } else if (item.get_catalog_id(cx)? == ItemId::GOLDEN_BOWL_WITH_PURE_WATER.id())
                || (item.get_catalog_id(cx)? == ItemId::GOLDEN_BOWL_WITH_PLAIN_WATER.id())
            {
                // The bowl may be gone before the drop runs, a deliberate deviation (design §2, U179).
                if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, item.get_catalog_id(cx)?)?))?
                    == ((-1) as i64)
                {
                    return Ok(());
                }
                player.message(cx, Some("You drop the bowl on the floor and the water spills out everywhere."))?;
                addobject_world_i32_i32_i32_i32(
                    cx,
                    player.get_world(cx)?,
                    ItemId::GOLDEN_BOWL.id(),
                    1,
                    player.get_x(cx)?,
                    player.get_y(cx)?,
                )?;
            } else if in_array_object_objects(
                cx,
                Obj::from(item.get_catalog_id(cx)?),
                &[
                    Obj::from(ItemId::A_CHUNK_OF_CRYSTAL.id()),
                    Obj::from(ItemId::A_LUMP_OF_CRYSTAL.id()),
                    Obj::from(ItemId::A_HUNK_OF_CRYSTAL.id()),
                    Obj::from(ItemId::A_RED_CRYSTAL.id()),
                    Obj::from(ItemId::A_GLOWING_RED_CRYSTAL.id()),
                ],
            )? {
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, item.get_catalog_id(cx)?)?))?;
            }
            Ok(())
        })
    }
}
