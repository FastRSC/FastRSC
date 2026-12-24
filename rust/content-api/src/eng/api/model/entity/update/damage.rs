//! `Damage` (model/entity/update/Damage.java): a splat on a mob, as content makes it.

use crate::api::model::entity::mob::Mob;
use crate::api::model::entity::update::damage::Damage;
use crate::cx::Cx;
use crate::eng::handles;
use crate::fault::{Fault, Result};
use fastrsc_server::model::MobRef;

pub(crate) struct Splat {
    pub mob: MobRef,
    pub damage: i32,
}

/// `new Damage(mob, damage)` (the facade's Damage.java:18-22).
pub fn damage_new(cx: &Cx, mob: Option<Mob>, damage: i32) -> Result<Damage> {
    let mob = handles::mob_ref(mob.ok_or_else(Fault::null)?)?;
    Ok(cx.content().heap.alloc(Splat { mob, damage }))
}
