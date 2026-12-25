//! Sleep words on a platform without AWT (`fastrsc.server.player.UnpaintedSleepWords`): `Captcha`'s every draw and
//! every word in its order, so the world goes on as it would, and where Captcha paints a custom client's word, an
//! empty black picture of the same size. What would need a picture read or painted before the first sleeper is
//! refused at boot: prerendered images in a data root whose conf loads them, a strategy other than upstream's, a
//! cache.

use super::captcha::{BLANK, Prerendered};
use super::sleep_draws;
use super::sleep_words::{Ready, SleepWords};
use super::sleepword_settings::SleepwordSettings;
use crate::fault::{Fault, Kind};
use crate::model::{GameWorld, PlayerId};
use crate::protocol::outbox::Pending;
use fastrsc_world::config::ConfigException;
use std::cell::Cell;
use std::rc::Rc;

pub struct UnpaintedSleepWords {
    words: Vec<String>,
    fonts: usize,
    settings: SleepwordSettings,
    /// The key generation the fonts were last sized under; none before the first generated word.
    sized: Cell<Option<i32>>,
}

impl UnpaintedSleepWords {
    /// `words` is the word list as `sleepwords` names it ([`super::sleepword_list::read`], else
    /// [`sleep_draws::words`]), `fonts` the files of the data root's `conf/server/fonts`. A [`ConfigException`] for
    /// what only a painting platform can make.
    pub fn new(
        words: Vec<String>,
        fonts: usize,
        sleepwords: SleepwordSettings,
    ) -> Result<UnpaintedSleepWords, ConfigException> {
        if sleepwords.custom_strategy.is_some() || sleepwords.authentic_strategy.is_some() || sleepwords.cache.is_some()
        {
            return Err(ConfigException::new(
                "sleepword_strategy, sleepword_authentic_strategy and sleepword_cache need a platform that paints \
                 pictures; this one draws none",
            ));
        }
        Ok(UnpaintedSleepWords { words, fonts, settings: sleepwords, sized: Cell::new(None) })
    }

    /// The sleep words of the world on `data_root`, as the Java's constructor reads them.
    #[cfg(feature = "host")]
    pub fn load(
        world: &GameWorld,
        data_root: &std::path::Path,
        sleepwords: SleepwordSettings,
    ) -> Result<UnpaintedSleepWords, ConfigException> {
        let server = data_root.join("conf").join("server");
        // A word list of the operator's, a deliberate deviation (design §2, D-sleepword-words): else words.list.
        let words = if sleepwords.words.is_some() {
            super::sleepword_list::read_file(&sleepwords.words_file(data_root))?
        } else {
            let file = server.join("words.list");
            sleep_draws::read_words(&file).map_err(|e| ConfigException::new(format!("{}: {e}", file.display())))?
        };
        let fonts = sleep_draws::font_names(&server.join("fonts")).map_or(0, |names| names.len());
        let unpainted = UnpaintedSleepWords::new(words, fonts, sleepwords)?;
        let game = &world.config.game;
        refuse_images(game.load_prerendered_sleepwords, &server.join("data").join("sleepwords"))?;
        refuse_images(game.load_special_prerendered_sleepwords, &server.join("data").join("specialsleepwords"))?;
        Ok(unpainted)
    }
}

#[cfg(feature = "host")]
fn refuse_images(loaded: bool, dir: &std::path::Path) -> Result<(), ConfigException> {
    if loaded && std::fs::read_dir(dir).is_ok_and(|mut files| files.next().is_some()) {
        return Err(ConfigException::new(format!(
            "{} holds prerendered sleep words, which this platform cannot read: it reads no pictures",
            dir.display()
        )));
    }
    Ok(())
}

impl SleepWords for UnpaintedSleepWords {
    fn using_prerendered(&self) -> bool {
        false
    }

    fn using_special(&self) -> bool {
        false
    }

    fn prerendered(&self, index: i32) -> Result<Rc<Prerendered>, Fault> {
        Err(Fault::new(
            Kind::Runtime,
            "java.lang.IndexOutOfBoundsException",
            Some(format!("no prerendered sleep words: {index}")),
        ))
    }

    fn prerendered_list(&self) -> &[Rc<Prerendered>] {
        &[]
    }

    fn special(&self) -> &[Rc<Prerendered>] {
        &[]
    }

    /// `Captcha`'s `generate_later` with no image loaded and upstream's strategies.
    fn generate_later(&self, world: &mut GameWorld, p: PlayerId) -> Result<Box<dyn Pending>, Fault> {
        let player = world.player(p);
        let (hash, custom) = (player.username_hash, player.profile.custom_sleep_captcha);
        let rng = world.streams.stream("sleepword", hash);
        if !custom {
            world.player_mut(p).sleepword = Some("asleep".to_string());
            return Ok(Box::new(Ready(sleep_draws::ASLEEP.to_vec())));
        }
        let word = self.words[sleep_draws::word_index(&mut world.streams, rng, self.words.len())?].clone();
        world.player_mut(p).sleepword = Some(word.clone());
        let generation = world.streams.generation();
        if self.sized.get() != Some(generation) {
            sleep_draws::font_sizes(&mut world.streams, self.fonts)?;
            self.sized.set(Some(generation));
        }
        sleep_draws::draw(&word, &mut world.streams, rng, self.fonts as i32)?;
        Ok(Box::new(Ready(BLANK.to_vec())))
    }

    fn checks_generated(&self) -> bool {
        self.settings.check_generated
    }
}
