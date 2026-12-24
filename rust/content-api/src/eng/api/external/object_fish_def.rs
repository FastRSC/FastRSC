//! `ObjectFishDef` (external/ObjectFishDef.java): a fish of one way of fishing a spot.

use crate::api::external::object_fish_def::ObjectFishDef;
use crate::cx::Cx;
use crate::eng::api::external::object_fishing_def::fish_def;
use crate::fault::Result;
use crate::lang::Arr;

/// `rate`: the fish's chance by level.
pub fn object_fish_def_rate(cx: &Cx, this: ObjectFishDef) -> Result<Option<Arr<f64>>> {
    fish_def(cx, this, |d| Some(Arr::from_vec(d.rate.to_array())))
}

pub fn object_fish_def_get_exp(cx: &Cx, this: ObjectFishDef) -> Result<i32> {
    fish_def(cx, this, |d| d.exp)
}

pub fn object_fish_def_get_id(cx: &Cx, this: ObjectFishDef) -> Result<i32> {
    fish_def(cx, this, |d| d.fish_id)
}

pub fn object_fish_def_get_req_level(cx: &Cx, this: ObjectFishDef) -> Result<i32> {
    fish_def(cx, this, |d| d.required_level)
}
