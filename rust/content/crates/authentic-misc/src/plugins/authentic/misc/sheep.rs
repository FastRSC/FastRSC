// Translated from fastrsc/content/plugins/authentic/misc/Sheep.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifinterrupted;
use fastrsc_content_api::api::plugins::functions::isbatchcomplete;
use fastrsc_content_api::api::plugins::functions::random;
use fastrsc_content_api::api::plugins::functions::startbatch;
use fastrsc_content_api::api::plugins::functions::thinkbubble;
use fastrsc_content_api::api::plugins::functions::updatebatch;
use fastrsc_content_api::api::plugins::triggers::use_npc_trigger::UseNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct Sheep {
    me: Weak<Sheep>,
}
impl Sheep {
    pub fn new(cx: &Cx) -> Result<Rc<Sheep>> {
        Ok(Rc::new_cyclic(|me| Sheep { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Sheep> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn batch_shear(&self, cx: &Cx, player: Player, item: Item) -> Result<()> {
        thinkbubble(cx, Some(item))?;
        player.message(cx, Some("You attempt to shear the sheep"))?;
        if random(cx, 0, 4)? != 0 {
            player.message(cx, Some("You get some wool"))?;
            give(cx, Some(player), ItemId::WOOL.id(), 1)?;
        } else {
            player.message(cx, Some("The sheep manages to get away from you!"))?;
            return Ok(());
        }
        delay(cx, 2).await?;
        // Repeat
        updatebatch(cx)?;
        if (!ifinterrupted(cx)?) && (!isbatchcomplete(cx)?) {
            Box::pin(self.batch_shear(cx, player, item)).await?;
        }
        Ok(())
    }
}
impl UseNpcTrigger for Sheep {
    fn block_use_npc(&self, cx: &Cx, player: Player, npc: Npc, item: Item) -> Result<bool> {
        return Ok((npc.get_id(cx)? == NpcId::SHEEP.id()) && (item.get_catalog_id(cx)? == ItemId::SHEARS.id()));
    }
    fn on_use_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            npc.reset_path(cx)?;
            let mut repeat: i32 = 1;
            if nn(&config(cx)?)?.batch_progression(cx)? {
                repeat = player.get_carried_items(cx)?.get_inventory(cx)?.get_free_slots(cx)?;
            }
            startbatch(cx, repeat)?;
            self.batch_shear(cx, player, item).await?;
            Ok(())
        })
    }
}
