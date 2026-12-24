use crate::api::model::entity::mob::Mob;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.model.entity.update.Damage`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Damage(pub Handle);
handle!(Damage);
impl Damage {
    pub fn new(cx: &Cx, _mob: Option<Mob>, _damage: i32) -> Result<Damage> {
        crate::eng::api::model::entity::update::damage::damage_new(cx, _mob, _damage)
    }
}
