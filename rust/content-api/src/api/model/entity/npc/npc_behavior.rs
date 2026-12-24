#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.model.entity.npc.NpcBehavior`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct NpcBehavior(pub Handle);
handle!(NpcBehavior);
impl NpcBehavior {
    pub fn retreat(self, cx: &Cx) -> Result<()> {
        crate::eng::api::model::entity::npc::npc_behavior::npc_behavior_retreat(cx, self)
    }
}
