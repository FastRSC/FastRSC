use crate::api::util::rng::purpose::Purpose;
use crate::cx::Cx;
use crate::eng::handles::{self, Tag};
use crate::fault::{Fault, Result};

const NAMES: [&str; 2] = ["tongues", "mining-gem"];

pub(crate) fn name(purpose: Purpose) -> Result<&'static str> {
    if !handles::is(purpose.0, Tag::Purpose) {
        return Err(Fault::null());
    }
    Ok(NAMES[handles::payload(purpose.0) as usize])
}

pub fn tongues(_cx: &Cx) -> Result<Purpose> {
    Ok(Purpose(handles::make(Tag::Purpose, 0)))
}

pub fn mining_gem(_cx: &Cx) -> Result<Purpose> {
    Ok(Purpose(handles::make(Tag::Purpose, 1)))
}
