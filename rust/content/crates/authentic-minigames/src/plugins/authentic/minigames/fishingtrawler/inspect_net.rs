// Translated from fastrsc/content/plugins/authentic/minigames/fishingtrawler/InspectNet.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::content::minigame::fishingtrawler::fishing_trawler::FishingTrawler;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct InspectNet {
    me: Weak<InspectNet>,
}
impl InspectNet {
    pub fn new(cx: &Cx) -> Result<Rc<InspectNet>> {
        Ok(Rc::new_cyclic(|me| InspectNet { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<InspectNet> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl OpLocTrigger for InspectNet {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok((obj.get_id(cx)? == 1102) || (obj.get_id(cx)? == 1101));
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            mes(cx, &["you inspect the net"])?;
            delay(cx, 3).await?;
            let trawler: Option<FishingTrawler> = player.get_world(cx)?.get_fishing_trawler(cx, Some(player))?;
            if trawler.is_some() && nn(&trawler)?.is_net_broken(cx)? {
                player.message(cx, Some("it's begining to rip"))?;
                if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::ROPE.id(), Some(false))? {
                    player.message(cx, Some("you'll need some rope to fix it"))?;
                    return Ok(());
                }
                mes(cx, &["you attempt to fix it with your rope"])?;
                delay(cx, 3).await?;
                if data_conversions::random(cx, 0, 1)? == 0 {
                    // The rope may be gone by the end of the attempt, a deliberate deviation (design §2, U182).
                    if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::ROPE.id(), Some(false))? {
                        return Ok(());
                    }
                    player.message(cx, Some("you manage to fix the net"))?;
                    let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::ROPE.id())?))?;
                    nn(&trawler)?.set_net_broken(cx, false)?;
                } else {
                    player.message(cx, Some("but you fail in the harsh conditions"))?;
                }
            } else {
                player.message(cx, Some("it is not damaged"))?;
            }
            Ok(())
        })
    }
}
