//! `Skills` (constants/Skills.java): the world's skill table, the engine's.

use crate::api::constants::skills::Skills;
use crate::cx::Cx;
use crate::eng::handles::{self, Tag};
use crate::eng::world;
use crate::fault::{Fault, Result, Throwable};
use fastrsc_java::string as jstr;

fn table(this: Skills) -> Result<()> {
    if handles::is(this.0, Tag::SkillTable) { Ok(()) } else { Err(Fault::null()) }
}

/// `getSkillName` (Skills.java:27-29): the short name; off the table, the exception of the immutable list's array.
pub fn skills_get_skill_name(cx: &Cx, this: Skills, skill_index: i32) -> Result<String> {
    table(this)?;
    world(cx, |w| {
        let names = &w.skills.short_names;
        usize::try_from(skill_index).ok().and_then(|i| names.get(i)).map(|n| n.to_string()).ok_or_else(|| {
            Fault::with(
                Throwable::ArrayIndexOutOfBoundsException,
                format!("Index {skill_index} out of bounds for length {}", names.len()),
            )
        })
    })
}

pub fn skills_get_skills_count(cx: &Cx, this: Skills) -> Result<i32> {
    table(this)?;
    Ok(world(cx, |w| w.skills.names.len() as i32))
}

/// `getSkillIndex` (Skills.java:37-44): the first skill of that short or long name, any case; -1 for none.
pub fn skills_get_skill_index(cx: &Cx, this: Skills, skill_name: &str) -> Result<i32> {
    table(this)?;
    Ok(world(cx, |w| {
        let t = &w.skills;
        (0..t.names.len())
            .find(|&i| {
                jstr::equals_ignore_case(t.short_names[i], skill_name)
                    || jstr::equals_ignore_case(t.names[i], skill_name)
            })
            .map_or(-1, |i| i as i32)
    }))
}
