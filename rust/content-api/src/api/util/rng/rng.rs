use crate::api::model::entity::mob::Mob;
use crate::api::util::rng::purpose::Purpose;
use crate::api::util::rng::scope::Scope;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.util.rng.Rng`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Rng(pub Handle);
handle!(Rng);
pub fn scope(cx: &Cx, _purpose: Purpose, _owner: Option<Mob>) -> Result<Scope> {
    crate::eng::api::util::rng::rng::scope(cx, _purpose, _owner)
}
