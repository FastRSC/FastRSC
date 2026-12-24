//! `Constants` (constants/Constants.java): the world's tables of names.

use crate::api::constants::constants::Constants;
use crate::api::constants::skills::Skills;
use crate::cx::Cx;
use crate::eng::handles::{self, Tag};
use crate::fault::{Fault, Result};

pub fn constants_get_skills(_cx: &Cx, this: Constants) -> Result<Skills> {
    if !handles::is(this.0, Tag::Constants) {
        return Err(Fault::null());
    }
    Ok(Skills(handles::make(Tag::SkillTable, 0)))
}
