// Translated from fastrsc/content/plugins/authentic/misc/CoalTrucks.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifheld;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::plugins::triggers::use_loc_trigger::UseLocTrigger;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct CoalTrucks {
    me: Weak<CoalTrucks>,
}
impl CoalTrucks {
    pub const COAL_TRUCK: i32 = 383;
    pub fn new(cx: &Cx) -> Result<Rc<CoalTrucks>> {
        Ok(Rc::new_cyclic(|me| CoalTrucks { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<CoalTrucks> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl OpLocTrigger for CoalTrucks {
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if obj.get_id(cx)? == CoalTrucks::COAL_TRUCK {
                if player.get_cache(cx)?.has_key(cx, Some("coal_truck"))?
                    && (player.get_cache(cx)?.get_int(cx, "coal_truck")? > 0)
                {
                    let coal_left: i32 = player.get_cache(cx)?.get_int(cx, "coal_truck")?;
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some("You remove a piece of coal from the truck"),
                    )?;
                    give(cx, Some(player), ItemId::COAL.id(), 1)?;
                    player.get_cache(cx)?.set(cx, "coal_truck", coal_left - 1)?;
                } else {
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some("there is no coal left in the truck\""),
                    )?;
                }
            }
            Ok(())
        })
    }
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok(obj.get_id(cx)? == CoalTrucks::COAL_TRUCK);
    }
}
impl UseLocTrigger for CoalTrucks {
    fn block_use_loc(&self, cx: &Cx, player: Player, obj: GameObject, item: Item) -> Result<bool> {
        return Ok((obj.get_id(cx)? == CoalTrucks::COAL_TRUCK) && (item.get_catalog_id(cx)? == ItemId::COAL.id()));
    }
    fn on_use_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (obj.get_id(cx)? == CoalTrucks::COAL_TRUCK) && (item.get_catalog_id(cx)? == ItemId::COAL.id()) {
                let coal_amount: i32 =
                    player.get_carried_items(cx)?.get_inventory(cx)?.count_id_i32(cx, ItemId::COAL.id())?;
                for i in 0..coal_amount {
                    // The coal may be gone after a pass's wait, a deliberate deviation (design §2, U179).
                    if !ifheld(cx, player, ItemId::COAL.id(), 1)? {
                        return Ok(());
                    }
                    if player.get_cache(cx)?.has_key(cx, Some("coal_truck"))? {
                        if player.get_cache(cx)?.get_int(cx, "coal_truck")? >= 120 {
                            player.message(cx, Some("The coal truck is full"))?;
                            break;
                        }
                        let coal_deposited: i32 = player.get_cache(cx)?.get_int(cx, "coal_truck")?;
                        player.get_cache(cx)?.set(cx, "coal_truck", coal_deposited + 1)?;
                    } else {
                        player.get_cache(cx)?.set(cx, "coal_truck", 1)?;
                    }
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some("You put a piece of coal in the truck"),
                    )?;
                    let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::COAL.id())?))?;
                    delay_none(cx).await?;
                }
            }
            Ok(())
        })
    }
}
