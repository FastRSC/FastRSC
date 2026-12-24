//! `ObjectRunecraftDef` (external/ObjectRunecraftDef.java) over the world image's record.

use crate::api::external::object_runecraft_def::ObjectRunecraftDef;
use crate::cx::Cx;
use crate::eng::handles::{self, Tag};
use crate::eng::world;
use crate::fault::{Fault, Result};
use fastrsc_world::defs::RunecraftDef;

pub(crate) fn def<R>(cx: &Cx, this: ObjectRunecraftDef, f: impl FnOnce(&RunecraftDef) -> R) -> Result<R> {
    if !handles::is(this.0, Tag::RunecraftDef) {
        return Err(Fault::null());
    }
    let id = handles::payload(this.0) as i32;
    world(cx, |w| w.image.definitions.object_runecraft.get(&id).map(f)).ok_or_else(Fault::null)
}

pub fn object_runecraft_def_get_required_lvl(cx: &Cx, this: ObjectRunecraftDef) -> Result<i32> {
    def(cx, this, |d| d.required_lvl)
}

pub fn object_runecraft_def_get_exp(cx: &Cx, this: ObjectRunecraftDef) -> Result<i32> {
    def(cx, this, |d| d.exp)
}

pub fn object_runecraft_def_get_rune_id(cx: &Cx, this: ObjectRunecraftDef) -> Result<i32> {
    def(cx, this, |d| d.rune_id)
}

pub fn object_runecraft_def_get_rune_name(cx: &Cx, this: ObjectRunecraftDef) -> Result<String> {
    def(cx, this, |d| d.rune_name.clone())?.ok_or_else(Fault::null)
}
