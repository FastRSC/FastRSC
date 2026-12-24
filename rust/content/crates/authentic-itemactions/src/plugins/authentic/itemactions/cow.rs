// Translated from fastrsc/content/plugins/authentic/itemactions/Cow.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::thinkbubble;
use fastrsc_content_api::api::plugins::triggers::use_npc_trigger::UseNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct Cow {
    me: Weak<Cow>,
}
impl Cow {
    pub fn new(cx: &Cx) -> Result<Rc<Cow>> {
        Ok(Rc::new_cyclic(|me| Cow { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Cow> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl UseNpcTrigger for Cow {
    fn block_use_npc(&self, cx: &Cx, player: Player, npc: Npc, item: Item) -> Result<bool> {
        return Ok(((npc.get_id(cx)? == NpcId::COW_DAIRY.id()) && (item.get_catalog_id(cx)? == ItemId::BUCKET.id()))
            || ((npc.get_id(cx)? == NpcId::COW_ATTACKABLE.id()) && (item.get_catalog_id(cx)? == ItemId::BUCKET.id())));
    }
    fn on_use_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            npc.reset_path(cx)?;
            thinkbubble(cx, Some(item))?;
            if player.get_carried_items(cx)?.get_inventory(cx)?.has_in_inventory(cx, item.get_catalog_id(cx)?)? {
                // The trigger's item is still carried at the plugin's first run (design §2, U178).
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, item.get_catalog_id(cx)?)?))?;
                let _ = player
                    .get_carried_items(cx)?
                    .get_inventory(cx)?
                    .add(cx, Some(Item::new(cx, ItemId::MILK.id())?))?;
            }
            mes(cx, &["You milk the cow"])?;
            delay(cx, 5).await?;
            Ok(())
        })
    }
}
