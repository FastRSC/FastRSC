//! `ObjectMiningDef` (external/ObjectMiningDef.java) over the world image's record.

use crate::api::external::object_mining_def::ObjectMiningDef;
use crate::cx::Cx;
use crate::eng::handles::{self, Tag};
use crate::eng::world;
use crate::fault::{Fault, Result};
use fastrsc_world::defs::MiningDef;

pub(crate) fn def<R>(cx: &Cx, this: ObjectMiningDef, f: impl FnOnce(&MiningDef) -> R) -> Result<R> {
    if !handles::is(this.0, Tag::MiningDef) {
        return Err(Fault::null());
    }
    let id = handles::payload(this.0) as i32;
    world(cx, |w| w.image.definitions.object_mining.get(&id).map(f)).ok_or_else(Fault::null)
}

pub fn object_mining_def_get_exp(cx: &Cx, this: ObjectMiningDef) -> Result<i32> {
    def(cx, this, |d| d.exp)
}

pub fn object_mining_def_get_ore_id(cx: &Cx, this: ObjectMiningDef) -> Result<i32> {
    def(cx, this, |d| d.ore_id)
}

pub fn object_mining_def_get_req_level(cx: &Cx, this: ObjectMiningDef) -> Result<i32> {
    def(cx, this, |d| d.required_lvl)
}

pub fn object_mining_def_get_depletion(cx: &Cx, this: ObjectMiningDef) -> Result<i32> {
    def(cx, this, |d| d.depletion)
}

pub fn object_mining_def_get_respawn_time(cx: &Cx, this: ObjectMiningDef) -> Result<i32> {
    def(cx, this, |d| d.respawn_time)
}
