//! `NPCDef` (external/NPCDef.java) over the world image's record.

use crate::api::external::npc_def::NPCDef;
use crate::cx::Cx;
use crate::eng::handles::{self, Tag};
use crate::eng::world;
use crate::fault::{Fault, Result, Throwable};
use fastrsc_world::defs::NpcDef;

/// `sprites`' length (NPCDef.java:26).
const SPRITES: i32 = 12;

fn read<R>(cx: &Cx, this: NPCDef, f: impl FnOnce(&NpcDef) -> R) -> Result<R> {
    if !handles::is(this.0, Tag::NpcDef) {
        return Err(Fault::null());
    }
    let id = handles::payload(this.0) as i32;
    world(cx, |w| w.image.definitions.npc(id).map(f)).ok_or_else(Fault::null)
}

pub fn npc_def_get_name(cx: &Cx, this: NPCDef) -> Result<Option<String>> {
    read(cx, this, |d| d.name.clone())
}

pub fn npc_def_combat_level(cx: &Cx, this: NPCDef) -> Result<i32> {
    read(cx, this, |d| d.combat_level)
}

pub fn npc_def_hits(cx: &Cx, this: NPCDef) -> Result<i32> {
    read(cx, this, |d| d.hits)
}

pub fn npc_def_get_hits(cx: &Cx, this: NPCDef) -> Result<i32> {
    read(cx, this, |d| d.hits)
}

pub fn npc_def_get_ranged(cx: &Cx, this: NPCDef) -> Result<i32> {
    read(cx, this, |d| d.ranged)
}

/// `NPCDef.getSprite`: one of twelve, 0 past the definition's own.
pub fn npc_def_get_sprite(cx: &Cx, this: NPCDef, index: i32) -> Result<i32> {
    let sprites = read(cx, this, |d| d.sprites.clone())?;
    if !(0..SPRITES).contains(&index) {
        return Err(Fault::with(
            Throwable::ArrayIndexOutOfBoundsException,
            format!("Index {index} out of bounds for length {SPRITES}"),
        ));
    }
    Ok(sprites.get(index as usize).copied().unwrap_or(0))
}

pub fn npc_def_is_members(cx: &Cx, this: NPCDef) -> Result<bool> {
    read(cx, this, |d| d.members)
}
