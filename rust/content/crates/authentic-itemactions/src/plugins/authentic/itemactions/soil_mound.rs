// Translated from fastrsc/content/plugins/authentic/itemactions/SoilMound.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifinterrupted;
use fastrsc_content_api::api::plugins::functions::isbatchcomplete;
use fastrsc_content_api::api::plugins::functions::startbatch;
use fastrsc_content_api::api::plugins::functions::thinkbubble;
use fastrsc_content_api::api::plugins::functions::updatebatch;
use fastrsc_content_api::api::plugins::triggers::use_loc_trigger::UseLocTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct SoilMound {
    me: Weak<SoilMound>,
}
impl SoilMound {
    pub fn new(cx: &Cx) -> Result<Rc<SoilMound>> {
        Ok(Rc::new_cyclic(|me| SoilMound { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<SoilMound> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn batch_fill(&self, cx: &Cx, player: Player, mut bucket: Option<Item>, filled_id: i32) -> Result<()> {
        bucket = player.get_carried_items(cx)?.get_inventory(cx)?.get(
            cx,
            player.get_carried_items(cx)?.get_inventory(cx)?.get_last_index_by_id(
                cx,
                nn(&bucket)?.get_catalog_id(cx)?,
                Some(false),
            )?,
        )?;
        if bucket.is_none() {
            return Ok(());
        }
        thinkbubble(cx, bucket)?;
        player.message(cx, Some("you fill the bucket with soil"))?;
        let _ = player.get_carried_items(cx)?.remove(cx, bucket)?;
        give(cx, Some(player), filled_id, 1)?;
        delay_none(cx).await?;
        updatebatch(cx)?;
        if (!ifinterrupted(cx)?) && (!isbatchcomplete(cx)?) {
            Box::pin(self.batch_fill(cx, player, bucket, filled_id)).await?;
        }
        Ok(())
    }
}
impl UseLocTrigger for SoilMound {
    fn block_use_loc(&self, cx: &Cx, player: Player, obj: GameObject, item: Item) -> Result<bool> {
        return Ok((obj.get_id(cx)? == 1276) && (item.get_catalog_id(cx)? == ItemId::BUCKET.id()));
    }
    fn on_use_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let item_id: i32 = item.get_catalog_id(cx)?;
            let refilled_id: i32 = ItemId::SOIL.id();
            if item.get_noted(cx)? || (item_id != ItemId::BUCKET.id()) {
                player.message(cx, Some("Nothing interesting happens"))?;
                return Ok(());
            }
            let mut repeat: i32 = 1;
            if nn(&config(cx)?)?.batch_progression(cx)? {
                repeat = player.get_carried_items(cx)?.get_inventory(cx)?.count_id(cx, item_id, Some(false))?;
            }
            startbatch(cx, repeat)?;
            self.batch_fill(cx, player, Some(item), refilled_id).await?;
            Ok(())
        })
    }
}
