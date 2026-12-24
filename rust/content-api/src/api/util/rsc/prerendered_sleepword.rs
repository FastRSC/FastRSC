#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.util.rsc.PrerenderedSleepword`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct PrerenderedSleepword(pub Handle);
handle!(PrerenderedSleepword);
impl PrerenderedSleepword {
    pub fn correct_word(self, cx: &Cx) -> Result<Option<String>> {
        crate::eng::api::util::rsc::prerendered_sleepword::prerendered_sleepword_correct_word(cx, self)
    }
    pub fn filename(self, cx: &Cx) -> Result<Option<String>> {
        crate::eng::api::util::rsc::prerendered_sleepword::prerendered_sleepword_filename(cx, self)
    }
    pub fn know_the_correct_word(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::util::rsc::prerendered_sleepword::prerendered_sleepword_know_the_correct_word(cx, self)
    }
}
