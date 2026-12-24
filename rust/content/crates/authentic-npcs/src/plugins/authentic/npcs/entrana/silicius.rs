// Translated from fastrsc/content/plugins/authentic/npcs/entrana/Silicius.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct Silicius {
    me: Weak<Silicius>,
}
impl Silicius {
    pub fn new(cx: &Cx) -> Result<Rc<Silicius>> {
        Ok(Rc::new_cyclic(|me| Silicius { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Silicius> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl TalkNpcTrigger for Silicius {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::SILICIUS.id() {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "The monks of Entrana are always in need of vials",
                        "You can help us by making vials in this very room",
                        "If you do, I will automatically trade you bank notes for them",
                    ],
                )
                .await?;
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::SILICIUS.id());
    }
}
