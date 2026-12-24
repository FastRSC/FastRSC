// Translated from fastrsc/content/plugins/shared/EscapeNpc.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::triggers::escape_npc_trigger::EscapeNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct EscapeNpc {
    me: Weak<EscapeNpc>,
}
impl EscapeNpc {
    pub fn new(cx: &Cx) -> Result<Rc<EscapeNpc>> {
        Ok(Rc::new_cyclic(|me| EscapeNpc { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<EscapeNpc> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl EscapeNpcTrigger for EscapeNpc {
    fn on_escape_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            Ok(())
            // nothing to do
        })
    }
    fn block_escape_npc(&self, cx: &Cx, player: Player, npc: Npc) -> Result<bool> {
        return Ok(false);
    }
}
