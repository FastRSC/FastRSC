// Translated from fastrsc/content/plugins/authentic/itemactions/InvItemPoisoning.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::external::item_definition::ItemDefinition;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::world::world::World;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifheld;
use fastrsc_content_api::api::plugins::triggers::use_inv_trigger::UseInvTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct InvItemPoisoning {
    me: Weak<InvItemPoisoning>,
}
impl InvItemPoisoning {
    pub fn new(cx: &Cx) -> Result<Rc<InvItemPoisoning>> {
        Ok(Rc::new_cyclic(|me| InvItemPoisoning { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<InvItemPoisoning> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn apply_poison(&self, cx: &Cx, player: Player, item: Item) -> Result<()> {
        let mut make_amount: i32 = 1;
        let mut max_amount: i32 = 0;
        let raw_item_name: String =
            fastrsc_java::string::to_lower_case(&nn(&item.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?);
        let mut proc_item_name: String;
        if nn(&item.get_def(cx, player.get_world(cx)?)?)?.is_stackable(cx)? {
            //6 darts or 5 bolts/arrows
            max_amount = if raw_item_name.contains("dart") { 6 } else { 5 };
            make_amount = if ifheld(cx, player, item.get_catalog_id(cx)?, max_amount)? {
                max_amount
            } else {
                player.get_carried_items(cx)?.get_inventory(cx)?.count_id_i32(cx, item.get_catalog_id(cx)?)?
            };
            proc_item_name = "some ".to_string();
            if raw_item_name.contains("dart") {
                proc_item_name = format!("{}darts", proc_item_name.clone());
            } else if raw_item_name.contains("bolt") {
                proc_item_name = format!("{}bolts", proc_item_name.clone());
            } else if raw_item_name.contains("arrow") {
                proc_item_name = format!("{}arrows", proc_item_name.clone());
            } else {
                proc_item_name = format!(
                    "{}{}{}",
                    proc_item_name.clone(),
                    raw_item_name,
                    (if !raw_item_name.ends_with("s") { "s".to_string() } else { "".to_string() })
                );
            }
            proc_item_name = format!("{}!", proc_item_name.clone());
        } else {
            proc_item_name = format!("a {}.", raw_item_name);
        }
        let poisoned_item: Option<Item> = self.get_poisoned_item(
            cx,
            player.get_world(cx)?,
            nn(&item.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?,
        )?;
        if poisoned_item.is_some() {
            if (player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::WEAPON_POISON.id())?))?
                != ((-1) as i64))
                && (player
                    .get_carried_items(cx)?
                    .remove(cx, Some(Item::new_i32_i32(cx, item.get_catalog_id(cx)?, make_amount)?))?
                    != ((-1) as i64))
            {
                player.message(cx, Some(&format!("You poison {}", proc_item_name)))?;
                give(cx, Some(player), nn(&poisoned_item)?.get_catalog_id(cx)?, make_amount)?;
            }
        } else {
            player.message(cx, Some("Nothing interesting happens"))?;
        }
        Ok(())
    }
    pub fn get_poisoned_item(&self, cx: &Cx, world: World, name: String) -> Result<Option<Item>> {
        let poisoned_version: String = format!("Poisoned {}", name);
        let poisoned_version2: String = format!("Poison {}", name);
        {
            let mut i: i32 = 0;
            while i < world.get_server(cx)?.get_entity_handler(cx)?.items(cx)?.size() {
                let def: Option<ItemDefinition> = world.get_server(cx)?.get_entity_handler(cx)?.get_item_def(cx, i)?;
                if fastrsc_java::string::equals_ignore_case(&nn(&def)?.get_name(cx)?, &poisoned_version)
                    || fastrsc_java::string::equals_ignore_case(&nn(&def)?.get_name(cx)?, &poisoned_version2)
                {
                    return Ok(Some(Item::new(cx, i)?));
                }
                i += 1;
            }
        }
        return Ok(None);
    }
}
impl UseInvTrigger for InvItemPoisoning {
    fn block_use_inv(&self, cx: &Cx, player: Player, inv_index: i32, item1: Item, item2: Item) -> Result<bool> {
        return Ok((item1.get_catalog_id(cx)? == ItemId::WEAPON_POISON.id())
            || (item2.get_catalog_id(cx)? == ItemId::WEAPON_POISON.id()));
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
            if item1.get_catalog_id(cx)? == ItemId::WEAPON_POISON.id() {
                self.apply_poison(cx, player, item2)?;
            } else if item2.get_catalog_id(cx)? == ItemId::WEAPON_POISON.id() {
                self.apply_poison(cx, player, item1)?;
            }
            Ok(())
        })
    }
}
