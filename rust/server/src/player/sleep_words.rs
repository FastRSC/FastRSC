//! A world's sleep words (`fastrsc.server.player.SleepWords`, upstream's `CaptchaGenerator`): what
//! [`super::sleep`] sends a sleeper and checks the answer against, and the prerendered lists content reads.
//! [`super::captcha::Captcha`] has a generated word's picture painted; [`super::unpainted_sleep_words`] makes every
//! draw it makes and no picture.

use super::captcha::Prerendered;
use crate::fault::Fault;
use crate::model::{GameWorld, PlayerId};
use crate::protocol::outbox::Pending;
use std::rc::Rc;

pub trait SleepWords {
    /// `usingPrerenderedSleepwords`: the data root held at least one image.
    fn using_prerendered(&self) -> bool;

    /// `usingPrerenderedSleepwordsSpecial`: the data root held at least one special image.
    fn using_special(&self) -> bool;

    fn prerendered(&self, index: i32) -> Result<Rc<Prerendered>, Fault>;

    /// `prerenderedSleepwords`, in the order their indices count.
    fn prerendered_list(&self) -> &[Rc<Prerendered>];

    /// `prerenderedSleepwordsSpecial`, in the order their indices count.
    fn special(&self) -> &[Rc<Prerendered>];

    /// `CaptchaGenerator.generateCaptcha` (CaptchaGenerator.java:49-88): the image's bytes to come, every draw made
    /// before this returns.
    fn generate_later(&self, world: &mut GameWorld, p: PlayerId) -> Result<Box<dyn Pending>, Fault>;

    /// [`SleepWords::generate_later`], waited for.
    fn generate(&self, world: &mut GameWorld, p: PlayerId) -> Result<Vec<u8>, Fault> {
        Ok(self.generate_later(world, p)?.join())
    }

    /// Whether a generated word's answer is checked against it; upstream checks only a prerendered or queued word's
    /// (SleepHandler.java:46-50, :53-64).
    fn checks_generated(&self) -> bool;
}

/// A payload made already: a completed future.
pub struct Ready(pub Vec<u8>);

impl Pending for Ready {
    fn is_done(&self) -> bool {
        true
    }

    fn join(self: Box<Self>) -> Vec<u8> {
        self.0
    }
}
