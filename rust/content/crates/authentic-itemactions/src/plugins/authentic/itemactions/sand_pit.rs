// Translated from fastrsc/content/plugins/authentic/itemactions/SandPit.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::ifinterrupted;
use fastrsc_content_api::api::plugins::functions::isbatchcomplete;
use fastrsc_content_api::api::plugins::functions::startbatch;
use fastrsc_content_api::api::plugins::functions::thinkbubble;
use fastrsc_content_api::api::plugins::functions::updatebatch;
use fastrsc_content_api::api::plugins::triggers::use_loc_trigger::UseLocTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct SandPit {
    me: Weak<SandPit>,
}
impl SandPit {
    pub fn new(cx: &Cx) -> Result<Rc<SandPit>> {
        Ok(Rc::new_cyclic(|me| SandPit { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<SandPit> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn batch_sand(&self, cx: &Cx, player: Player, mut item: Option<Item>) -> Result<()> {
        item = player.get_carried_items(cx)?.get_inventory(cx)?.get(
            cx,
            player.get_carried_items(cx)?.get_inventory(cx)?.get_last_index_by_id(
                cx,
                nn(&item)?.get_catalog_id(cx)?,
                Some(false),
            )?,
        )?;
        thinkbubble(cx, item)?;
        player.message(cx, Some("you fill the bucket with sand"))?;
        let _ = player.get_carried_items(cx)?.remove(cx, item)?;
        let _ = player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(Item::new(cx, ItemId::SAND.id())?))?;
        delay_none(cx).await?;
        // Repeat
        updatebatch(cx)?;
        if (!ifinterrupted(cx)?) && (!isbatchcomplete(cx)?) {
            Box::pin(self.batch_sand(cx, player, item)).await?;
        }
        Ok(())
    }
}
impl UseLocTrigger for SandPit {
    fn block_use_loc(&self, cx: &Cx, player: Player, obj: GameObject, item: Item) -> Result<bool> {
        return Ok((obj.get_id(cx)? == 302) && (item.get_catalog_id(cx)? == ItemId::BUCKET.id()));
    }
    fn on_use_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if item.get_catalog_id(cx)? != ItemId::BUCKET.id() {
                player.message(cx, Some("Nothing interesting happens"))?;
                return Ok(());
            }
            let mut repeat: i32 = 1;
            if nn(&config(cx)?)?.batch_progression(cx)? {
                repeat = player.get_carried_items(cx)?.get_inventory(cx)?.count_id(
                    cx,
                    item.get_catalog_id(cx)?,
                    Some(false),
                )?;
            }
            startbatch(cx, repeat)?;
            self.batch_sand(cx, player, Some(item)).await?;
            Ok(())
        })
    }
}
