// Translated from fastrsc/content/plugins/authentic/misc/CutWeb.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::external::item_definition::ItemDefinition;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::plugins::functions::addloc;
use fastrsc_content_api::api::plugins::functions::changeloc;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::delloc;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::triggers::op_bound_trigger::OpBoundTrigger;
use fastrsc_content_api::api::plugins::triggers::use_bound_trigger::UseBoundTrigger;
use fastrsc_content_api::api::util::rsc::formulae;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct CutWeb {
    me: Weak<CutWeb>,
}
impl CutWeb {
    pub const WEB: i32 = 24;
    pub fn new(cx: &Cx) -> Result<Rc<CutWeb>> {
        Ok(Rc::new_cyclic(|me| CutWeb { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<CutWeb> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl OpBoundTrigger for CutWeb {
    fn block_op_bound(&self, cx: &Cx, player: Player, obj: GameObject, click: i32) -> Result<bool> {
        return Ok(player.get_config(cx)?.want_leftclick_webs(cx)? && (obj.get_id(cx)? == CutWeb::WEB));
    }
    fn on_op_bound<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, click: i32) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let mut can_cut: bool = false;
            //First, check their equipment for an appropriate weapon
            if nn(&config(cx)?)?.want_equipment_tab(cx)? {
                let weapon: Option<Item> = player.get_carried_items(cx)?.get_equipment(cx)?.get(cx, 4)?;
                if weapon.is_some() {
                    can_cut = true;
                }
            }
            if !can_cut {
                //Next check their inventory for an appropriate weapon
                let mut inventory_item: Option<Item> = None;
                {
                    let mut i: i32 = 0;
                    while i < player.get_carried_items(cx)?.get_inventory(cx)?.size(cx)? {
                        inventory_item = player.get_carried_items(cx)?.get_inventory(cx)?.get(cx, i)?;
                        if inventory_item.is_some()
                            && (nn(&nn(&inventory_item)?.get_def(cx, player.get_world(cx)?)?)?
                                .get_wield_position(cx)?
                                == 4)
                        {
                            can_cut = true;
                        }
                        i += 1;
                    }
                }
                if !can_cut {
                    //Lastly, check if they have a knife
                    if player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::KNIFE.id())? {
                        can_cut = true;
                    }
                }
            }
            if can_cut {
                mes(cx, &["You try to destroy the web..."])?;
                delay(cx, 3).await?;
                if formulae::cut_web(cx)? {
                    player.message(cx, Some("You slice through the web"))?;
                    delay_none(cx).await?;
                    delloc(cx, Some(obj))?;
                    addloc(cx, obj.get_world(cx)?, obj.get_loc(cx)?, 30000)?;
                } else {
                    player.message(cx, Some("You fail to cut through it"))?;
                    delay_none(cx).await?;
                }
            } else {
                player.message(cx, Some("Nothing interesting happens"))?;
                delay_none(cx).await?;
            }
            Ok(())
        })
    }
}
impl UseBoundTrigger for CutWeb {
    fn block_use_bound(&self, cx: &Cx, player: Player, obj: GameObject, item: Item) -> Result<bool> {
        return Ok(obj.get_id(cx)? == CutWeb::WEB);
    }
    fn on_use_bound<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if obj.get_id(cx)? == CutWeb::WEB {
                let def: Option<ItemDefinition> = item.get_def(cx, player.get_world(cx)?)?;
                let name: String = fastrsc_java::string::to_lower_case(&nn(&def)?.get_name(cx)?);
                if ((name.contains("staff") || name.contains("bow")) || name.contains("cythe"))
                    || ((nn(&def)?.get_wield_position(cx)? != 4) && (item.get_catalog_id(cx)? != ItemId::KNIFE.id()))
                {
                    player.message(cx, Some("Nothing interesting happens"))?;
                    return Ok(());
                }
                mes(cx, &["You try to destroy the web..."])?;
                delay(cx, 3).await?;
                if formulae::cut_web(cx)? {
                    player.message(cx, Some("You slice through the web"))?;
                    action_sender::send_sound(cx, player, Some("combat1"))?;
                    changeloc(cx, Some(obj), nn(&config(cx)?)?.scaled_game_ms(cx, 30000)? as i32, 16)?;
                } else {
                    player.message(cx, Some("You fail to cut through it"))?;
                    delay_none(cx).await?;
                }
            }
            Ok(())
        })
    }
}
