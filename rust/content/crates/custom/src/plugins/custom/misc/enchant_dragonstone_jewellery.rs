// Translated from fastrsc/content/plugins/custom/misc/EnchantDragonstoneJewellery.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::spells::Spells;
use fastrsc_content_api::api::external::spell_def::SpellDef;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::net::rsc::handlers::spell_handler;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::ifheld;
use fastrsc_content_api::api::plugins::functions::in_array_object_objects;
use fastrsc_content_api::api::plugins::functions::multi_player_strs;
use fastrsc_content_api::api::plugins::triggers::spell_inv_trigger::SpellInvTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct EnchantDragonstoneJewellery {
    me: Weak<EnchantDragonstoneJewellery>,
}
impl EnchantDragonstoneJewellery {
    pub fn new(cx: &Cx) -> Result<Rc<EnchantDragonstoneJewellery>> {
        Ok(Rc::new_cyclic(|me| EnchantDragonstoneJewellery { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<EnchantDragonstoneJewellery> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl SpellInvTrigger for EnchantDragonstoneJewellery {
    fn block_spell_inv(
        &self,
        cx: &Cx,
        player: Player,
        inv_index: i32,
        item_id: i32,
        spell_enum: Spells,
    ) -> Result<bool> {
        return Ok(((player.get_config(cx)?.want_equipment_tab(cx)?
            && in_array_object_objects(
                cx,
                Obj::from(item_id),
                &[Obj::from(ItemId::DRAGONSTONE_CROWN.id()), Obj::from(ItemId::DRAGONSTONE_RING.id())],
            )?)
            && (spell_enum == Spells::ENCHANT_LVL5_AMULET)));
    }
    fn on_spell_inv<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item_id: i32,
        spell_enum: Spells,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let spell_def: Option<SpellDef> =
                player.get_world(cx)?.get_server(cx)?.get_entity_handler(cx)?.get_spell_def(cx, spell_enum)?;
            if spell_def.is_none() {
                return Ok(());
            }
            let mut item_make_id: i32 = 0;
            let mut jewelry_type: String = "".to_string();
            let mut choice: i32 = -1;
            match ItemId::get_by_id(cx, item_id)? {
                ItemId::DRAGONSTONE_CROWN => {
                    player.message(cx, Some("What type of dragonstone crown would you like to make?"))?;
                    delay_none(cx).await?;
                    jewelry_type = "crown".to_string();
                    choice = multi_player_strs(cx, player, &["Crown of the Herbalist", "Crown of the Occult"]).await?;
                    if choice == 0 {
                        item_make_id = ItemId::CROWN_OF_THE_HERBALIST.id();
                    } else if choice == 1 {
                        item_make_id = ItemId::CROWN_OF_THE_OCCULT.id();
                    } else {
                        return Ok(());
                    }
                }
                ItemId::DRAGONSTONE_RING => {
                    player.message(cx, Some("What type of dragonstone ring would you like to make?"))?;
                    delay_none(cx).await?;
                    jewelry_type = "ring".to_string();
                    choice = multi_player_strs(cx, player, &["Ring of Wealth", "Ring of Avarice"]).await?;
                    if choice == 0 {
                        item_make_id = ItemId::RING_OF_WEALTH.id();
                    } else if choice == 1 {
                        item_make_id = ItemId::RING_OF_AVARICE.id();
                    } else {
                        return Ok(());
                    }
                }
                _ => {}
            }
            // The jewel may be gone by the answer to the menu, a deliberate deviation (design §2, U179).
            if !ifheld(cx, player, item_id, 1)? {
                return Ok(());
            }
            if !spell_handler::check_and_remove_runes(cx, player, spell_def)? {
                return Ok(());
            }
            if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, item_id)?))? == ((-1) as i64) {
                return Ok(());
            }
            let _ = player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(Item::new(cx, item_make_id)?))?;
            spell_handler::finalize_spell(
                cx,
                player,
                spell_def,
                &format!("You succesfully enchant the {}", jewelry_type),
            )?;
            Ok(())
        })
    }
}
