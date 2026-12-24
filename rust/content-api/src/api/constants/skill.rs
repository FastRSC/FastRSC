#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.constants.Skill`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Skill(pub Handle);
handle!(Skill);
impl Skill {
    pub fn equals(self, cx: &Cx, _arg0: Obj) -> Result<bool> {
        crate::eng::api::constants::skill::skill_equals(cx, self, _arg0)
    }
    pub fn id(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::constants::skill::skill_id(cx, self)
    }
    pub fn name(self, cx: &Cx) -> Result<String> {
        crate::eng::api::constants::skill::skill_name(cx, self)
    }
}
pub fn agility(cx: &Cx) -> Result<Skill> {
    crate::eng::api::constants::skill::agility(cx)
}
pub fn attack(cx: &Cx) -> Result<Skill> {
    crate::eng::api::constants::skill::attack(cx)
}
pub fn cooking(cx: &Cx) -> Result<Skill> {
    crate::eng::api::constants::skill::cooking(cx)
}
pub fn crafting(cx: &Cx) -> Result<Skill> {
    crate::eng::api::constants::skill::crafting(cx)
}
pub fn defense(cx: &Cx) -> Result<Skill> {
    crate::eng::api::constants::skill::defense(cx)
}
pub fn evilmagic(cx: &Cx) -> Result<Skill> {
    crate::eng::api::constants::skill::evilmagic(cx)
}
pub fn firemaking(cx: &Cx) -> Result<Skill> {
    crate::eng::api::constants::skill::firemaking(cx)
}
pub fn fishing(cx: &Cx) -> Result<Skill> {
    crate::eng::api::constants::skill::fishing(cx)
}
pub fn fletching(cx: &Cx) -> Result<Skill> {
    crate::eng::api::constants::skill::fletching(cx)
}
pub fn goodmagic(cx: &Cx) -> Result<Skill> {
    crate::eng::api::constants::skill::goodmagic(cx)
}
pub fn harvesting(cx: &Cx) -> Result<Skill> {
    crate::eng::api::constants::skill::harvesting(cx)
}
pub fn herblaw(cx: &Cx) -> Result<Skill> {
    crate::eng::api::constants::skill::herblaw(cx)
}
pub fn hits(cx: &Cx) -> Result<Skill> {
    crate::eng::api::constants::skill::hits(cx)
}
pub fn influence(cx: &Cx) -> Result<Skill> {
    crate::eng::api::constants::skill::influence(cx)
}
pub fn magic(cx: &Cx) -> Result<Skill> {
    crate::eng::api::constants::skill::magic(cx)
}
pub fn mining(cx: &Cx) -> Result<Skill> {
    crate::eng::api::constants::skill::mining(cx)
}
pub fn none(cx: &Cx) -> Result<Skill> {
    crate::eng::api::constants::skill::none(cx)
}
pub fn prayer(cx: &Cx) -> Result<Skill> {
    crate::eng::api::constants::skill::prayer(cx)
}
pub fn prayevil(cx: &Cx) -> Result<Skill> {
    crate::eng::api::constants::skill::prayevil(cx)
}
pub fn praygood(cx: &Cx) -> Result<Skill> {
    crate::eng::api::constants::skill::praygood(cx)
}
pub fn ranged(cx: &Cx) -> Result<Skill> {
    crate::eng::api::constants::skill::ranged(cx)
}
pub fn runecraft(cx: &Cx) -> Result<Skill> {
    crate::eng::api::constants::skill::runecraft(cx)
}
pub fn smithing(cx: &Cx) -> Result<Skill> {
    crate::eng::api::constants::skill::smithing(cx)
}
pub fn strength(cx: &Cx) -> Result<Skill> {
    crate::eng::api::constants::skill::strength(cx)
}
pub fn thieving(cx: &Cx) -> Result<Skill> {
    crate::eng::api::constants::skill::thieving(cx)
}
pub fn woodcutting(cx: &Cx) -> Result<Skill> {
    crate::eng::api::constants::skill::woodcutting(cx)
}
