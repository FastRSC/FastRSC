//! `ObjectFishingDef` (external/ObjectFishingDef.java): one way of fishing a spot, over the world image's record.

use crate::api::external::object_fish_def::ObjectFishDef;
use crate::api::external::object_fishing_def::ObjectFishingDef;
use crate::api::model::world::world::World;
use crate::cx::Cx;
use crate::eng::api::external::object_woodcutting_def::rate_at;
use crate::eng::api::util::rsc::data_conversions;
use crate::eng::handles::{self, Tag};
use crate::eng::world;
use crate::fault::{Fault, Result};
use crate::lang::Arr;
use fastrsc_world::defs::{FishDef, FishingDef};

/// A way's handle: the spot's id and the click.
pub(crate) fn way(id: i32, click: usize) -> ObjectFishingDef {
    ObjectFishingDef(handles::make(Tag::FishingDef, (u64::from(id as u32) << 8) | click as u64))
}

fn fish_of(this: ObjectFishingDef, k: usize) -> ObjectFishDef {
    ObjectFishDef(handles::make(Tag::FishDef, (handles::payload(this.0) << 8) | k as u64))
}

fn def<R>(cx: &Cx, this: ObjectFishingDef, f: impl FnOnce(&FishingDef) -> R) -> Result<R> {
    if !handles::is(this.0, Tag::FishingDef) {
        return Err(Fault::null());
    }
    let key = handles::payload(this.0);
    let (id, click) = ((key >> 8) as u32 as i32, (key & 0xff) as usize);
    world(cx, |w| w.image.definitions.object_fishing.get(&id).and_then(|ways| ways.get(click)).map(f))
        .ok_or_else(Fault::null)
}

/// `def.defs()`, which the constructor of a way with none dereferences.
fn fish<R>(cx: &Cx, this: ObjectFishingDef, f: impl FnOnce(&[FishDef]) -> R) -> Result<R> {
    def(cx, this, |d| d.defs.as_deref().map(f))?.ok_or_else(Fault::null)
}

pub(crate) fn fish_def<R>(cx: &Cx, this: ObjectFishDef, f: impl FnOnce(&FishDef) -> R) -> Result<R> {
    if !handles::is(this.0, Tag::FishDef) {
        return Err(Fault::null());
    }
    let key = handles::payload(this.0);
    let way = ObjectFishingDef(handles::make(Tag::FishingDef, key >> 8));
    fish(cx, way, |fish| fish.get((key & 0xff) as usize).map(f))?.ok_or_else(Fault::null)
}

pub fn object_fishing_def_get_bait_id(cx: &Cx, this: ObjectFishingDef) -> Result<i32> {
    def(cx, this, |d| d.bait_id)
}

pub fn object_fishing_def_get_net_id(cx: &Cx, this: ObjectFishingDef) -> Result<i32> {
    def(cx, this, |d| d.net_id)
}

pub fn object_fishing_def_get_depletion(cx: &Cx, this: ObjectFishingDef) -> Result<i32> {
    def(cx, this, |d| d.depletion)
}

pub fn object_fishing_def_get_respawn_time(cx: &Cx, this: ObjectFishingDef) -> Result<i32> {
    def(cx, this, |d| d.respawn_time)
}

pub fn object_fishing_def_get_fish_defs(cx: &Cx, this: ObjectFishingDef) -> Result<Arr<Option<ObjectFishDef>>> {
    let count = fish(cx, this, <[FishDef]>::len)?;
    Ok(Arr::from_vec((0..count).map(|k| Some(fish_of(this, k))).collect()))
}

/// `getReqLevel` (ObjectFishingDef.java:38-46): the lowest level any of its fish needs, the level limit at most.
pub fn object_fishing_def_get_req_level(cx: &Cx, this: ObjectFishingDef, _world: World) -> Result<i32> {
    let limit = world(cx, |w| w.config.game.player_level_limit);
    fish(cx, this, |fish| fish.iter().map(|d| d.required_level).fold(limit, i32::min))
}

/// `fishingAttemptResult` (ObjectFishingDef.java:56-64): one draw, and the first fish whose rate at the level is
/// over it.
pub fn object_fishing_def_fishing_attempt_result(
    cx: &Cx,
    this: ObjectFishingDef,
    level: i32,
) -> Result<Option<ObjectFishDef>> {
    let roll = data_conversions::random_double(cx)?;
    fish(cx, this, |fish| {
        for (k, d) in fish.iter().enumerate() {
            if rate_at(&d.rate, level)? > roll {
                return Ok(Some(fish_of(this, k)));
            }
        }
        Ok(None)
    })?
}
