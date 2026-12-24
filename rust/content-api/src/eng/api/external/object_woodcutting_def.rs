//! `ObjectWoodcuttingDef` (external/ObjectWoodcuttingDef.java) over the world image's record.

use crate::api::external::object_woodcutting_def::ObjectWoodcuttingDef;
use crate::cx::Cx;
use crate::eng::handles::{self, Tag};
use crate::eng::world;
use crate::fault::{Fault, Result};
use fastrsc_world::defs::{RateTable, WoodcuttingDef};

pub(crate) fn def<R>(cx: &Cx, this: ObjectWoodcuttingDef, f: impl FnOnce(&WoodcuttingDef) -> R) -> Result<R> {
    if !handles::is(this.0, Tag::WoodcuttingDef) {
        return Err(Fault::null());
    }
    let id = handles::payload(this.0) as i32;
    world(cx, |w| w.image.definitions.object_woodcutting.get(&id).map(f)).ok_or_else(Fault::null)
}

pub fn object_woodcutting_def_get_exp(cx: &Cx, this: ObjectWoodcuttingDef) -> Result<i32> {
    def(cx, this, |d| d.exp)
}

pub fn object_woodcutting_def_get_fell(cx: &Cx, this: ObjectWoodcuttingDef) -> Result<i32> {
    def(cx, this, |d| d.fell)
}

pub fn object_woodcutting_def_get_log_id(cx: &Cx, this: ObjectWoodcuttingDef) -> Result<i32> {
    def(cx, this, |d| d.log_id)
}

pub fn object_woodcutting_def_get_req_level(cx: &Cx, this: ObjectWoodcuttingDef) -> Result<i32> {
    def(cx, this, |d| d.required_level)
}

pub fn object_woodcutting_def_get_respawn_time(cx: &Cx, this: ObjectWoodcuttingDef) -> Result<i32> {
    def(cx, this, |d| d.respawn_time)
}

/// `getRate` (ObjectWoodcuttingDef.java:39-50): the axe's table at the level, the bronze axe's for any other item.
pub fn object_woodcutting_def_get_rate(cx: &Cx, this: ObjectWoodcuttingDef, level: i32, axe: i32) -> Result<f64> {
    def(cx, this, |d| {
        let table = match axe {
            12 => &d.rate_iron,
            88 => &d.rate_steel,
            428 => &d.rate_black,
            203 => &d.rate_mithril,
            204 => &d.rate_adamantite,
            405 => &d.rate_rune,
            1480 => &d.rate_dragon,
            _ => &d.rate_bronze,
        };
        rate_at(table, level)
    })?
}

/// `rate[level]`.
pub(crate) fn rate_at(rates: &RateTable, level: i32) -> Result<f64> {
    match usize::try_from(level) {
        Ok(i) if i < rates.size() => Ok(rates.rate(i)),
        _ => Err(Fault::with(
            crate::fault::Throwable::ArrayIndexOutOfBoundsException,
            format!("Index {level} out of bounds for length {}", rates.size()),
        )),
    }
}
