// Translated from fastrsc/content/plugins/custom/minigames/pets/BabyBlueDragon.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::random;
use fastrsc_content_api::api::plugins::functions::thinkbubble;
use fastrsc_content_api::api::plugins::triggers::use_npc_trigger::UseNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct BabyBlueDragon {
    me: Weak<BabyBlueDragon>,
}
impl BabyBlueDragon {
    pub fn new(cx: &Cx) -> Result<Rc<BabyBlueDragon>> {
        Ok(Rc::new_cyclic(|me| BabyBlueDragon { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<BabyBlueDragon> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl UseNpcTrigger for BabyBlueDragon {
    fn block_use_npc(&self, cx: &Cx, player: Player, npc: Npc, item: Item) -> Result<bool> {
        return Ok((npc.get_id(cx)? == NpcId::BABY_BLUE_DRAGON.id())
            && (item.get_catalog_id(cx)? == ItemId::A_GLOWING_RED_CRYSTAL.id()));
    }
    fn on_use_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if nn(&config(cx)?)?.want_pets(cx)? {
                npc.reset_path(cx)?;
                //npc.resetRange();
                npc.face(cx, Some(player.into()))?;
                player.face(cx, Some(npc.into()))?;
                thinkbubble(cx, Some(item))?;
                player.message(cx, Some("You attempt to put the baby blue dragon in the crystal."))?;
                delay(cx, 2).await?;
                /*Npc nearbyNpc = getMultipleNpcsInArea(player, 5, NpcId.BABY_BLUE_DRAGON.id(), NpcId.BLUE_DRAGON.id(), NpcId.RED_DRAGON.id(), NpcId.DRAGON.id());
                if (nearbyNpc != null) {
                    int selected = npc.getRandom().nextInt(5);
                    if (selected == 0)
                        npcYell(player, nearbyNpc, "roar!");
                    else if (selected == 1)
                        npcYell(player, nearbyNpc, "grrrr!");
                    else if (selected == 2)
                        npcYell(player, nearbyNpc, "growl!");
                    else if (selected == 3)
                        npcYell(player, nearbyNpc, "grr!");
                    else if (selected == 4) {
                        npcYell(player, nearbyNpc, "roar!");
                    } else if (selected == 5) {
                        npcYell(player, nearbyNpc, "grrrarrr!");
                    }
                    message(player, 1300, "The nearby " + (nearbyNpc.getDef().getName().contains("dragon") ? nearbyNpc.getDef().getName() : "" + nearbyNpc.getDef().getName().toLowerCase()) + " take a sudden dislike to you.");
                    nearbyNpc.setChasing(player);
                    //transform(nearbyNpc, 11, true);
                    //attack(npc, nearbyNpc);
                }*/
                if random(cx, 0, 4)? != 0 {
                    player.message(cx, Some("You catch the baby blue dragon in the crystal."))?;
                    // The crystal may be gone by the end of the attempt, a deliberate deviation (design §2, U179).
                    if player
                        .get_carried_items(cx)?
                        .remove(cx, Some(Item::new(cx, ItemId::A_GLOWING_RED_CRYSTAL.id())?))?
                        == ((-1) as i64)
                    {
                        return Ok(());
                    }
                    give(cx, Some(player), ItemId::A_RED_CRYSTAL.id(), 1)?;
                    npc.remove(cx)?;
                } else {
                    player.message(cx, Some("The baby blue dragon manages to get away from you!"))?;
                }
            }
            Ok(())
        })
    }
}
