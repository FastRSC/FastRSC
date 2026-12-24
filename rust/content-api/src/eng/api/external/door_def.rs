//! `DoorDef` (external/DoorDef.java) over the world image's boundary record.

use crate::api::external::door_def::DoorDef;
use crate::cx::Cx;
use crate::eng::handles::{self, Tag};
use crate::eng::world;
use crate::fault::{Fault, Result};

pub fn door_def_name(cx: &Cx, this: DoorDef) -> Result<Option<String>> {
    if !handles::is(this.0, Tag::BoundaryDef) {
        return Err(Fault::null());
    }
    let id = handles::payload(this.0) as i32;
    world(cx, |w| w.image.definitions.boundary(id).map(|d| d.name.clone())).ok_or_else(Fault::null)
}
