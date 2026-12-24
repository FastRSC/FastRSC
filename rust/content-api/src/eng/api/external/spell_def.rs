//! `SpellDef` (external/SpellDef.java): a spell's definition, the engine's.

use crate::api::external::spell_def::SpellDef;
use crate::cx::Cx;
use crate::eng::handles::{self, Tag};
use crate::eng::world;
use crate::fault::{Fault, Result};

pub fn spell_def_get_name(cx: &Cx, this: SpellDef) -> Result<Option<String>> {
    if !handles::is(this.0, Tag::SpellDef) {
        return Err(Fault::null());
    }
    let at = handles::payload(this.0) as usize;
    world(cx, |w| w.image.definitions.spells.get(at).map(|d| d.name.clone())).ok_or_else(Fault::null)
}
