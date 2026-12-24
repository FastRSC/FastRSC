//! `PrerenderedSleepword` (util/rsc/PrerenderedSleepword.java): the name and word of one of the engine's sleep words,
//! which holds the images.

use crate::api::util::rsc::prerendered_sleepword::PrerenderedSleepword;
use crate::cx::Cx;
use crate::fault::Result;
use fastrsc_server::player::captcha::Prerendered;
use std::rc::Rc;

/// The view of one of the engine's words.
pub(crate) struct Word(pub Rc<Prerendered>);

pub(crate) fn of(cx: &Cx, word: Rc<Prerendered>) -> PrerenderedSleepword {
    cx.content().heap.alloc(Word(word))
}

pub(crate) fn word(cx: &Cx, this: PrerenderedSleepword) -> Result<Rc<Prerendered>> {
    Ok(cx.content().heap.get::<Word>(this.0)?.0.clone())
}

pub fn prerendered_sleepword_filename(cx: &Cx, this: PrerenderedSleepword) -> Result<Option<String>> {
    Ok(Some(word(cx, this)?.filename.clone()))
}

pub fn prerendered_sleepword_correct_word(cx: &Cx, this: PrerenderedSleepword) -> Result<Option<String>> {
    Ok(Some(word(cx, this)?.correct_word.clone()))
}

pub fn prerendered_sleepword_know_the_correct_word(cx: &Cx, this: PrerenderedSleepword) -> Result<bool> {
    Ok(word(cx, this)?.know_the_correct_word)
}
