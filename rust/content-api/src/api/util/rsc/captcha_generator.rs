use crate::api::util::rsc::prerendered_sleepword::PrerenderedSleepword;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.util.rsc.CaptchaGenerator`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct CaptchaGenerator(pub Handle);
handle!(CaptchaGenerator);
pub fn prerendered_sleepwords(cx: &Cx) -> Result<List<PrerenderedSleepword>> {
    crate::eng::api::util::rsc::captcha_generator::prerendered_sleepwords(cx)
}
pub fn prerendered_sleepwords_special(cx: &Cx) -> Result<List<PrerenderedSleepword>> {
    crate::eng::api::util::rsc::captcha_generator::prerendered_sleepwords_special(cx)
}
pub fn prerendered_sleepwords_special_size(cx: &Cx) -> Result<i32> {
    crate::eng::api::util::rsc::captcha_generator::prerendered_sleepwords_special_size(cx)
}
pub fn using_prerendered_sleepwords(cx: &Cx) -> Result<bool> {
    crate::eng::api::util::rsc::captcha_generator::using_prerendered_sleepwords(cx)
}
pub fn using_prerendered_sleepwords_special(cx: &Cx) -> Result<bool> {
    crate::eng::api::util::rsc::captcha_generator::using_prerendered_sleepwords_special(cx)
}
