#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.external.SpellDef`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct SpellDef(pub Handle);
handle!(SpellDef);
impl SpellDef {
    pub fn get_name(self, cx: &Cx) -> Result<Option<String>> {
        crate::eng::api::external::spell_def::spell_def_get_name(cx, self)
    }
}
