//! `GameObjectDef` (external/GameObjectDef.java) over the world image's scenery record.

use crate::api::external::game_object_def::GameObjectDef;
use crate::cx::Cx;
use crate::eng::handles::{self, Tag};
use crate::eng::world;
use crate::fault::{Fault, Result};
use fastrsc_world::defs::SceneryDef;

fn read<R>(cx: &Cx, this: GameObjectDef, f: impl FnOnce(&SceneryDef) -> R) -> Result<R> {
    if !handles::is(this.0, Tag::SceneryDef) {
        return Err(Fault::null());
    }
    let id = handles::payload(this.0) as i32;
    world(cx, |w| w.image.definitions.scenery(id).map(f)).ok_or_else(Fault::null)
}

pub fn game_object_def_get_name(cx: &Cx, this: GameObjectDef) -> Result<Option<String>> {
    read(cx, this, |d| d.name.clone())
}

pub fn game_object_def_command1(cx: &Cx, this: GameObjectDef) -> Result<Option<String>> {
    read(cx, this, |d| d.command1.clone())
}

pub fn game_object_def_command2(cx: &Cx, this: GameObjectDef) -> Result<Option<String>> {
    read(cx, this, |d| d.command2.clone())
}

pub fn game_object_def_get_height(cx: &Cx, this: GameObjectDef) -> Result<i32> {
    read(cx, this, |d| d.height)
}

pub fn game_object_def_get_object_model(cx: &Cx, this: GameObjectDef) -> Result<Option<String>> {
    read(cx, this, |d| d.object_model.clone())
}
