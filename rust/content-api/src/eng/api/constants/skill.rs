//! `Skill` (constants/Skill.java): a named skill, whose index is the world's skill table's for its name. A constant
//! is its place among the constants, so two reads of one are one handle.

use crate::api::constants::skill::Skill;
use crate::cx::Cx;
use crate::eng::handles::{self, Tag};
use crate::eng::world;
use crate::fault::{Fault, Result};
use crate::handle::Obj;
use fastrsc_server::model::GameWorld;

/// The constants in declaration order (Skill.java:19-44).
const NAMES: [&str; 26] = [
    "NONE",
    "ATTACK",
    "DEFENSE",
    "STRENGTH",
    "HITS",
    "RANGED",
    "PRAYER",
    "MAGIC",
    "COOKING",
    "WOODCUTTING",
    "FLETCHING",
    "FISHING",
    "FIREMAKING",
    "CRAFTING",
    "SMITHING",
    "MINING",
    "HERBLAW",
    "AGILITY",
    "THIEVING",
    "RUNECRAFT",
    "HARVESTING",
    "PRAYGOOD",
    "PRAYEVIL",
    "GOODMAGIC",
    "EVILMAGIC",
    "INFLUENCE",
];

pub(crate) fn constant(name: &str) -> Skill {
    let at = NAMES.iter().position(|n| *n == name).expect("a skill constant");
    Skill(handles::make(Tag::Skill, at as u64))
}

fn name(this: Skill) -> Result<&'static str> {
    if !handles::is(this.0, Tag::Skill) {
        return Err(Fault::null());
    }
    Ok(NAMES[handles::payload(this.0) as usize])
}

/// `Skill.id` (Skill.java:53-55): the place of the name in the world's table, upper-cased as `init` holds it
/// (Skill.java:62-74); -1 where the world has no such skill.
pub fn skill_id(cx: &Cx, this: Skill) -> Result<i32> {
    let name = name(this)?;
    Ok(world(cx, |w| index_of(w, name)))
}

pub(crate) fn index_of(w: &GameWorld, name: &str) -> i32 {
    w.skills.names.iter().position(|n| n.chars().flat_map(char::to_uppercase).eq(name.chars())).map_or(-1, |i| i as i32)
}

pub fn skill_name(_cx: &Cx, this: Skill) -> Result<String> {
    Ok(name(this)?.to_string())
}

/// `Object.equals`: a constant equals itself alone.
pub fn skill_equals(_cx: &Cx, this: Skill, arg0: Obj) -> Result<bool> {
    name(this)?;
    Ok(matches!(arg0, Obj::Handle(h) if h == this.0))
}

pub fn none(_cx: &Cx) -> Result<Skill> {
    Ok(constant("NONE"))
}

pub fn attack(_cx: &Cx) -> Result<Skill> {
    Ok(constant("ATTACK"))
}

pub fn defense(_cx: &Cx) -> Result<Skill> {
    Ok(constant("DEFENSE"))
}

pub fn strength(_cx: &Cx) -> Result<Skill> {
    Ok(constant("STRENGTH"))
}

pub fn hits(_cx: &Cx) -> Result<Skill> {
    Ok(constant("HITS"))
}

pub fn ranged(_cx: &Cx) -> Result<Skill> {
    Ok(constant("RANGED"))
}

pub fn prayer(_cx: &Cx) -> Result<Skill> {
    Ok(constant("PRAYER"))
}

pub fn magic(_cx: &Cx) -> Result<Skill> {
    Ok(constant("MAGIC"))
}

pub fn cooking(_cx: &Cx) -> Result<Skill> {
    Ok(constant("COOKING"))
}

pub fn woodcutting(_cx: &Cx) -> Result<Skill> {
    Ok(constant("WOODCUTTING"))
}

pub fn fletching(_cx: &Cx) -> Result<Skill> {
    Ok(constant("FLETCHING"))
}

pub fn fishing(_cx: &Cx) -> Result<Skill> {
    Ok(constant("FISHING"))
}

pub fn firemaking(_cx: &Cx) -> Result<Skill> {
    Ok(constant("FIREMAKING"))
}

pub fn crafting(_cx: &Cx) -> Result<Skill> {
    Ok(constant("CRAFTING"))
}

pub fn smithing(_cx: &Cx) -> Result<Skill> {
    Ok(constant("SMITHING"))
}

pub fn mining(_cx: &Cx) -> Result<Skill> {
    Ok(constant("MINING"))
}

pub fn herblaw(_cx: &Cx) -> Result<Skill> {
    Ok(constant("HERBLAW"))
}

pub fn agility(_cx: &Cx) -> Result<Skill> {
    Ok(constant("AGILITY"))
}

pub fn thieving(_cx: &Cx) -> Result<Skill> {
    Ok(constant("THIEVING"))
}

pub fn runecraft(_cx: &Cx) -> Result<Skill> {
    Ok(constant("RUNECRAFT"))
}

pub fn harvesting(_cx: &Cx) -> Result<Skill> {
    Ok(constant("HARVESTING"))
}

pub fn praygood(_cx: &Cx) -> Result<Skill> {
    Ok(constant("PRAYGOOD"))
}

pub fn prayevil(_cx: &Cx) -> Result<Skill> {
    Ok(constant("PRAYEVIL"))
}

pub fn goodmagic(_cx: &Cx) -> Result<Skill> {
    Ok(constant("GOODMAGIC"))
}

pub fn evilmagic(_cx: &Cx) -> Result<Skill> {
    Ok(constant("EVILMAGIC"))
}

pub fn influence(_cx: &Cx) -> Result<Skill> {
    Ok(constant("INFLUENCE"))
}

/// The index of the skill of that constant's name in the world's table, -1 where the world has no such skill.
pub(crate) fn id_of(cx: &Cx, name: &str) -> i32 {
    world(cx, |w| index_of(w, name))
}
