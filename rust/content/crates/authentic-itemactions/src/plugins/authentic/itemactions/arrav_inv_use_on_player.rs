// Translated from fastrsc/content/plugins/authentic/itemactions/ArravInvUseOnPlayer.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::triggers::use_player_trigger::UsePlayerTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct ArravInvUseOnPlayer {
    me: Weak<ArravInvUseOnPlayer>,
}
impl ArravInvUseOnPlayer {
    pub fn new(cx: &Cx) -> Result<Rc<ArravInvUseOnPlayer>> {
        Ok(Rc::new_cyclic(|me| ArravInvUseOnPlayer { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<ArravInvUseOnPlayer> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl UsePlayerTrigger for ArravInvUseOnPlayer {
    fn block_use_player(&self, cx: &Cx, player: Player, other_player: Player, item: Item) -> Result<bool> {
        if (!player.is_iron_man_none(cx)?) && (!other_player.is_iron_man_none(cx)?) {
            return Ok(false);
        }
        if (item.get_catalog_id(cx)? == ItemId::BROKEN_SHIELD_ARRAV_1.id())
            || (item.get_catalog_id(cx)? == ItemId::BROKEN_SHIELD_ARRAV_2.id())
        {
            return Ok(true);
        }
        if item.get_catalog_id(cx)? == ItemId::PHOENIX_GANG_WEAPON_KEY.id() {
            return Ok(true);
        }
        if item.get_catalog_id(cx)? == ItemId::CERTIFICATE.id() {
            return Ok(true);
        }
        if item.get_catalog_id(cx)? == ItemId::CANDLESTICK.id() {
            return Ok(true);
        }
        if item.get_catalog_id(cx)? == ItemId::MISCELLANEOUS_KEY.id() {
            return Ok(true);
        }
        return Ok(false);
    }
    fn on_use_player<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        other_player: Player,
        item: Item,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (((((item.get_catalog_id(cx)? == ItemId::MISCELLANEOUS_KEY.id())
                || (item.get_catalog_id(cx)? == ItemId::CANDLESTICK.id()))
                || (item.get_catalog_id(cx)? == ItemId::CERTIFICATE.id()))
                || (item.get_catalog_id(cx)? == ItemId::BROKEN_SHIELD_ARRAV_1.id()))
                || (item.get_catalog_id(cx)? == ItemId::BROKEN_SHIELD_ARRAV_2.id()))
                || (item.get_catalog_id(cx)? == ItemId::PHOENIX_GANG_WEAPON_KEY.id())
            {
                if other_player.get_carried_items(cx)?.get_inventory(cx)?.full(cx)? {
                    player
                        .message(cx, Some("Other player doesn't have enough inventory space to receive the object"))?;
                    return Ok(());
                }
                player.reset_path(cx)?;
                other_player.reset_path(cx)?;
                // The trigger's item is still carried at the plugin's first run (design §2, U178).
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, item.get_catalog_id(cx)?)?))?;
                give(cx, Some(other_player), item.get_catalog_id(cx)?, 1)?;
                mes(
                    cx,
                    &[format!(
                        "You give the {} to {}",
                        nn(&item.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?,
                        other_player.get_username(cx)?
                    )
                    .as_str()],
                )?;
                delay_none(cx).await?;
                other_player.message(
                    cx,
                    Some(&format!(
                        "{} has given you a {}",
                        player.get_username(cx)?,
                        nn(&item.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?
                    )),
                )?;
            }
            Ok(())
        })
    }
}
