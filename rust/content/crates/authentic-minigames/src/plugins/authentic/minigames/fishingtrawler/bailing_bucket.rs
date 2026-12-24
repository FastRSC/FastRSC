// Translated from fastrsc/content/plugins/authentic/minigames/fishingtrawler/BailingBucket.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::content::minigame::fishingtrawler::fishing_trawler::FishingTrawler;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::triggers::op_inv_trigger::OpInvTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct BailingBucket {
    me: Weak<BailingBucket>,
}
impl BailingBucket {
    pub fn new(cx: &Cx) -> Result<Rc<BailingBucket>> {
        Ok(Rc::new_cyclic(|me| BailingBucket { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<BailingBucket> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl OpInvTrigger for BailingBucket {
    fn on_op_inv<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item: Item,
        command: String,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            /*if (player.isBusy()) {
                return;
            }*/
            let trawler: Option<FishingTrawler> = player.get_world(cx)?.get_fishing_trawler(cx, Some(player))?;
            if trawler.is_some()
                && (nn(&nn(&trawler)?.get_ship_area_water(cx)?)?.in_bounds(cx, player.get_location(cx)?)?
                    || nn(&nn(&trawler)?.get_ship_area(cx)?)?.in_bounds(cx, player.get_location(cx)?)?)
            {
                // 1st stage boat
                if (player.get_y(cx)? >= 741) && (player.get_y(cx)? <= 743) {
                    player.message(cx, Some("you bail a little water..."))?;
                } else {
                    player.message(cx, Some("you begin to bail a bucket load of water"))?;
                }
                delay_none(cx).await?;
                nn(&trawler)?.bail_water(cx)?;
            } else {
                // player.message("");
            }
            Ok(())
        })
    }
    fn block_op_inv(&self, cx: &Cx, player: Player, inv_index: i32, item: Item, command: String) -> Result<bool> {
        return Ok(item.get_catalog_id(cx)? == ItemId::BAILING_BUCKET.id());
    }
}
