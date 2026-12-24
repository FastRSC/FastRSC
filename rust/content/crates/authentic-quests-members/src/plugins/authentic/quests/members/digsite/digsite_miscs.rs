// Translated from fastrsc/content/plugins/authentic/quests/members/digsite/DigsiteMiscs.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::get_current_level;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::drop_obj_trigger::DropObjTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct DigsiteMiscs {
    me: Weak<DigsiteMiscs>,
}
impl DigsiteMiscs {
    pub fn new(cx: &Cx) -> Result<Rc<DigsiteMiscs>> {
        Ok(Rc::new_cyclic(|me| DigsiteMiscs { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<DigsiteMiscs> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl DropObjTrigger for DigsiteMiscs {
    fn block_drop_obj(
        &self,
        cx: &Cx,
        player: Player,
        inv_index: i32,
        item: Item,
        from_inventory: bool,
    ) -> Result<bool> {
        return Ok(data_conversions::in_array(
            cx,
            Some(arr![
                ItemId::UNIDENTIFIED_LIQUID.id(),
                ItemId::NITROGLYCERIN.id(),
                ItemId::MIXED_CHEMICALS_1.id(),
                ItemId::MIXED_CHEMICALS_2.id(),
                ItemId::EXPLOSIVE_COMPOUND.id(),
            ]),
            item.get_catalog_id(cx)?,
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
            if item.get_catalog_id(cx)? == ItemId::UNIDENTIFIED_LIQUID.id() {
                player.message(cx, Some("bang!"))?;
                let _ =
                    player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::UNIDENTIFIED_LIQUID.id())?))?;
                player.damage(
                    cx,
                    (((get_current_level(cx, Some(player), skill::hits(cx)?.id(cx)?)? as f64) * 0.3) + 5.0) as i32,
                )?;
                say(cx, Some(player), None, &["Ow!"]).await?;
                player.message(cx, Some("The liquid exploded!"))?;
                player.message(cx, Some("You were injured by the burning liquid"))?;
            } else if (item.get_catalog_id(cx)? == ItemId::MIXED_CHEMICALS_1.id())
                || (item.get_catalog_id(cx)? == ItemId::MIXED_CHEMICALS_2.id())
            {
                player.message(cx, Some("bang!"))?;
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, item.get_catalog_id(cx)?)?))?;
                player.damage(cx, ((get_current_level(cx, Some(player), skill::hits(cx)?.id(cx)?)? / 2) + 6))?;
                say(cx, Some(player), None, &["Ow!"]).await?;
                player.message(cx, Some("The chemicals exploded!"))?;
                player.message(cx, Some("You were injured by the exploding liquid"))?;
            } else if item.get_catalog_id(cx)? == ItemId::NITROGLYCERIN.id() {
                player.message(cx, Some("bang!"))?;
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::NITROGLYCERIN.id())?))?;
                player.damage(cx, ((get_current_level(cx, Some(player), skill::hits(cx)?.id(cx)?)? / 2) - 3))?;
                say(cx, Some(player), None, &["Ow!"]).await?;
                player.message(cx, Some("The nitroglycerin exploded!"))?;
                player.message(cx, Some("You were injured by the exploding liquid"))?;
            } else if item.get_catalog_id(cx)? == ItemId::EXPLOSIVE_COMPOUND.id() {
                mes(cx, &["bang!"])?;
                delay(cx, 3).await?;
                let _ =
                    player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::EXPLOSIVE_COMPOUND.id())?))?;
                player.damage(cx, 61)?;
                say(cx, Some(player), None, &["Ow!"]).await?;
                player.message(cx, Some("The compound exploded!"))?;
                player.message(cx, Some("You were badly injured by the exploding liquid"))?;
            }
            Ok(())
        })
    }
}
