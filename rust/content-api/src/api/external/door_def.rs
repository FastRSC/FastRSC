#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.external.DoorDef`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct DoorDef(pub Handle);
handle!(DoorDef);
impl DoorDef {
    pub fn name(self, cx: &Cx) -> Result<Option<String>> {
        crate::eng::api::external::door_def::door_def_name(cx, self)
    }
}
