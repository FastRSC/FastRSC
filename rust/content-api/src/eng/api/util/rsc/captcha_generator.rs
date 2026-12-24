//! `CaptchaGenerator` (util/rsc/CaptchaGenerator.java), as content reaches it: the lists of prerendered sleep words
//! and whether each is in use, the engine's sleep words of the world whose plugin is running.

use crate::api::util::rsc::prerendered_sleepword::PrerenderedSleepword;
use crate::cx::Cx;
use crate::eng::api::util::rsc::prerendered_sleepword;
use crate::eng::world;
use crate::fault::{Fault, Result};
use crate::lang::List;
use fastrsc_server::player::captcha::Prerendered;
use std::rc::Rc;

/// The world's sleep words read by `f`; a world with none throws, as `sleep.captcha()` of a null `sleep` does
/// (World.java:72-77).
fn read<R>(cx: &Cx, f: impl FnOnce(&dyn fastrsc_server::player::sleep_words::SleepWords) -> R) -> Result<R> {
    let sleep = world(cx, |w| w.sleep.clone()).ok_or_else(Fault::null)?;
    Ok(f(sleep.captcha()))
}

fn views(cx: &Cx, words: Vec<Rc<Prerendered>>) -> List<PrerenderedSleepword> {
    List::from_vec(words.into_iter().map(|w| prerendered_sleepword::of(cx, w)).collect())
}

/// `prerenderedSleepwordsSpecialSize` (CaptchaGenerator.java:47-49).
pub fn prerendered_sleepwords_special_size(cx: &Cx) -> Result<i32> {
    read(cx, |s| s.special().len() as i32)
}

/// `usingPrerenderedSleepwords` (CaptchaGenerator.java:51-53): the data root held at least one image.
pub fn using_prerendered_sleepwords(cx: &Cx) -> Result<bool> {
    read(cx, |s| !s.prerendered_list().is_empty())
}

/// `usingPrerenderedSleepwordsSpecial` (CaptchaGenerator.java:55-57).
pub fn using_prerendered_sleepwords_special(cx: &Cx) -> Result<bool> {
    read(cx, |s| !s.special().is_empty())
}

/// `prerenderedSleepwords` (CaptchaGenerator.java:59-61), in the order their indices count.
pub fn prerendered_sleepwords(cx: &Cx) -> Result<List<PrerenderedSleepword>> {
    let words = read(cx, |s| s.prerendered_list().to_vec())?;
    Ok(views(cx, words))
}

/// `prerenderedSleepwordsSpecial` (CaptchaGenerator.java:63-65).
pub fn prerendered_sleepwords_special(cx: &Cx) -> Result<List<PrerenderedSleepword>> {
    let words = read(cx, |s| s.special().to_vec())?;
    Ok(views(cx, words))
}
