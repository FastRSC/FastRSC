// Translated from fastrsc/content/plugins/authentic/quests/members/undergroundpass/npcs/UndergroundPassKalrag.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::triggers::kill_npc_trigger::KillNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct UndergroundPassKalrag {
    me: Weak<UndergroundPassKalrag>,
}
impl UndergroundPassKalrag {
    pub fn new(cx: &Cx) -> Result<Rc<UndergroundPassKalrag>> {
        Ok(Rc::new_cyclic(|me| UndergroundPassKalrag { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<UndergroundPassKalrag> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl KillNpcTrigger for UndergroundPassKalrag {
    fn block_kill_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::KALRAG.id());
    }
    fn on_kill_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::KALRAG.id() {
                mes(cx, &["kalrag slumps to the floor"])?;
                delay(cx, 3).await?;
                mes(cx, &["poison flows from the corpse over the soil"])?;
                delay(cx, 3).await?;
                if (!player.get_cache(cx)?.has_key(cx, Some("poison_on_doll"))?)
                    && (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::UNDERGROUND_PASS)? == 6)
                {
                    if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::A_DOLL_OF_IBAN.id(), Some(false))? {
                        mes(cx, &["you smear the doll of iban in the poisoned blood"])?;
                        delay(cx, 3).await?;
                        player.message(cx, Some("it smells horrific"))?;
                        player.get_cache(cx)?.store(cx, Some("poison_on_doll"), true)?;
                    } else {
                        mes(cx, &["it quikly seeps away into the earth"])?;
                        delay(cx, 3).await?;
                        player.message(cx, Some("you dare not collect any without ibans doll"))?;
                    }
                }
            }
            Ok(())
        })
    }
}
