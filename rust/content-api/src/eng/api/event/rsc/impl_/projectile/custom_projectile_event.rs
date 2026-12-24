//! `CustomProjectileEvent` (event/rsc/impl/projectile/CustomProjectileEvent.java): a projectile of no damage whose
//! landing is the subclass's `doSpell`; each subclass is its own kind in the store.

use super::{Shot, projectile, single_tick};
use crate::api::event::rsc::duplication_strategy::DuplicationStrategy;
use crate::api::event::rsc::impl_::projectile::custom_projectile_event::{
    CustomProjectileEvent, CustomProjectileEventHooks,
};
use crate::api::model::entity::mob::Mob;
use crate::api::model::world::world::World;
use crate::cx::Cx;
use crate::eng::api::event::rsc::game_tick_event::ClassRun;
use crate::eng::{handles, world};
use crate::fault::{Fault, Result};
use crate::handle::{Handle, HandleType};
use fastrsc_server::combat::projectiles;
use std::rc::Rc;

struct Spell {
    shot: Shot,
    hooks: Rc<dyn CustomProjectileEventHooks>,
}

impl ClassRun for Spell {
    fn java_class(&self) -> &'static str {
        self.hooks.java_class()
    }

    /// `action` (CustomProjectileEvent.java:19-30): the spell at any range, then an NPC turns on the player who cast
    /// it.
    fn run(&self, cx: &Cx, this: Handle) -> Result<()> {
        single_tick(cx, this, || {
            self.hooks.do_spell(cx, CustomProjectileEvent::of(this))?;
            let s = self.shot;
            world(cx, |w| projectiles::chase_after_effect(w, s.caster, s.opponent, s.should_chase));
            Ok(())
        })
    }
}

/// `new CustomProjectileEvent(world, caster, opponent, type)` (CustomProjectileEvent.java:11-17): a
/// `ProjectileEvent` of no damage whose NPC turns on its caster.
pub fn custom_projectile_event_new_with(
    cx: &Cx,
    _world: World,
    caster: Mob,
    opponent: Option<Mob>,
    r#type: i32,
    hooks: Rc<dyn CustomProjectileEventHooks>,
) -> Result<CustomProjectileEvent> {
    let caster = handles::mob_ref(caster)?;
    let opponent = handles::mob_ref(opponent.ok_or_else(Fault::null)?)?;
    let shot = Shot { caster, opponent, damage: 0, r#type, should_chase: true };
    projectile(cx, shot, DuplicationStrategy::ONE_PER_MOB, Rc::new(Spell { shot, hooks }))
}
