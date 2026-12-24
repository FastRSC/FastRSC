//! How a sleep word becomes a picture (`fastrsc.server.player.SleepwordStrategy`): the custom client is sent the
//! picture as a PNG, an authentic client its run-length image, as for a prerendered file
//! (CaptchaGenerator.java:90-140). Every draw a picture takes is made by the strategy's draw, on the game thread, in
//! its order; the picture is painted later from those draws alone ([`super::captcha::Painter`]).

use super::captcha::Drawing;
use super::sleepword_strategies::{Lettering, LetteringDrawing};
use crate::fault::Fault;
use std::rc::Rc;

/// Upstream's colourful picture of a generated word (`makeColourfulRSCLCaptcha`, CaptchaGenerator.java:337-361).
pub const COLOURFUL: &str = "colourful";
/// White capitals on black, one bit a pixel, each letter's face, size, slant, weight and place drawn: the authentic
/// look.
pub const PLAIN: &str = "plain";
/// [`PLAIN`]'s letters turned and crowded, the word bent along a wave, crossed by lines and speckled.
pub const NOISY: &str = "noisy";

pub const NAMES: [&str; 3] = [COLOURFUL, PLAIN, NOISY];

pub enum Strategy {
    /// Upstream's colourful picture: [`super::sleep_draws::draw`]'s draws, in the fonts sized as upstream sizes
    /// them at the moment of a draw.
    Colourful,
    Lettering(Lettering),
}

impl Strategy {
    pub fn name(&self) -> &'static str {
        match self {
            Strategy::Colourful => COLOURFUL,
            Strategy::Lettering(l) => l.name(),
        }
    }

    /// Whether an authentic client's image of the picture shows all of it: white on black. Upstream's conversion
    /// keeps only near-white pixels (CaptchaGenerator.java:235), so of a colourful picture it keeps only the white
    /// letters.
    pub fn monochrome(&self) -> bool {
        matches!(self, Strategy::Lettering(_))
    }
}

/// Every draw one picture of a word took, which the picture comes from alone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Drawn {
    /// The fonts' sizes, in file-name order, and the letters' draws.
    Colourful {
        sizes: Rc<Vec<i32>>,
        drawing: Drawing,
    },
    Lettering(LetteringDrawing),
}

/// The strategy named `name`, an `IllegalArgumentException` for a name not in [`NAMES`]; `fonts` is how many of the
/// data root's fonts loaded (`CaptchaGenerator.loadFonts`, CaptchaGenerator.java:376-386).
pub fn of(name: &str, fonts: usize) -> Result<Strategy, Fault> {
    match name {
        COLOURFUL => Ok(Strategy::Colourful),
        PLAIN => Ok(Strategy::Lettering(Lettering::new(PLAIN, fonts, false))),
        NOISY => Ok(Strategy::Lettering(Lettering::new(NOISY, fonts, true))),
        _ => {
            Err(Fault::illegal_argument(format!("a sleep word strategy is one of [{}], not {name}", NAMES.join(", "))))
        }
    }
}
