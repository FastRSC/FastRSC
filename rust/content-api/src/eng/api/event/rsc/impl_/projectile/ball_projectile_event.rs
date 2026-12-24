//! `BallProjectileEvent` (event/rsc/impl/projectile/BallProjectileEvent.java): the gnome ball thrown, a
//! `BenignProjectileEvent` whose landing is the subclass's `doSpell`.

use super::single_tick;
use crate::api::event::rsc::duplication_strategy::DuplicationStrategy;
use crate::api::event::rsc::impl_::projectile::ball_projectile_event::{BallProjectileEvent, BallProjectileEventHooks};
use crate::api::model::entity::mob::Mob;
use crate::api::model::world::world::World;
use crate::cx::Cx;
use crate::eng::api::event::rsc::game_tick_event::{self as event, ClassRun, Run};
use crate::eng::api::model::entity::entity;
use crate::eng::{handles, world};
use crate::fault::{Fault, Result};
use crate::handle::{Handle, HandleType, Obj};
use fastrsc_server::combat::projectiles;
use fastrsc_server::model::MobRef;
use std::rc::Rc;

struct Ball(Rc<dyn BallProjectileEventHooks>);

impl ClassRun for Ball {
    fn java_class(&self) -> &'static str {
        self.0.java_class()
    }

    /// `action` (BallProjectileEvent.java:12-17): the subclass's landing in place of the benign one's, so a ball
    /// thrown between players leaves both marked.
    fn run(&self, cx: &Cx, this: Handle) -> Result<()> {
        single_tick(cx, this, || self.0.do_spell(cx, BallProjectileEvent::of(this)))
    }
}

/// `new BallProjectileEvent(world, caster, opponent, type)` (BallProjectileEvent.java:8-10): a
/// `BenignProjectileEvent` of no damage (BenignProjectileEvent.java:17-28), one tick, one per caster; between players
/// both marked with it, then the projectile shown.
pub fn ball_projectile_event_new_with(
    cx: &Cx,
    _world: World,
    caster: Mob,
    opponent: Option<Mob>,
    r#type: i32,
    hooks: Rc<dyn BallProjectileEventHooks>,
) -> Result<BallProjectileEvent> {
    let caster = handles::mob_ref(caster)?;
    let this: BallProjectileEvent = event::make(
        cx,
        Some(caster),
        1,
        "Benign Projectile Event",
        DuplicationStrategy::ONE_PER_MOB,
        Run::Class(Rc::new(Ball(hooks))),
    )?;
    let is_player = |m: MobRef| matches!(m, MobRef::Player(_));
    let opponent = handles::mob_ref(opponent.ok_or_else(Fault::null)?)?;
    event::hold(cx, this.handle(), caster)?;
    event::hold(cx, this.handle(), opponent)?;
    if is_player(caster) && is_player(opponent) {
        entity::set_attribute(cx, caster, "benignprojectile", Obj::Handle(this.handle()));
        entity::set_attribute(cx, opponent, "benignprojectile", Obj::Handle(this.handle()));
    }
    world(cx, |w| projectiles::show(w, caster, opponent, r#type));
    Ok(this)
}
