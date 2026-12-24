//! The [`super::sleepword_strategy`] strategies' draws (`fastrsc.server.player.SleepwordStrategies`).

use super::sleep_image;
use crate::fault::Fault;
use crate::rng::{StreamId, Streams};
use fastrsc_java::string;

const LINES: usize = 2;
const SPECKS: usize = 80;
const HOLES: usize = 60;

/// Capitals in white on black, one bit a pixel and never smoothed, as the original game's sleep words were (the
/// archive's pictures): per letter a face of the data root's fonts, a size, a slant, a weight, a lift and the gap
/// after it; with `noise`, each letter also turned, the gaps closer, the word bent along a wave, two lines across
/// it, white specks around it and black ones in it.
pub struct Lettering {
    name: &'static str,
    /// The fonts that loaded; a data root without one draws in the JDK's own, which depends on the host.
    fonts: i32,
    noise: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Letter {
    pub font: i32,
    pub size: i32,
    pub bold: bool,
    pub slant: i32,
    pub lift: i32,
    pub turn: i32,
    pub gap: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LetteringDrawing {
    pub word: String,
    pub left: i32,
    pub letters: Vec<Letter>,
    pub wave: i32,
    pub period: i32,
    pub phase: i32,
    pub lines: Vec<i32>,
    pub specks: Vec<i32>,
    pub holes: Vec<i32>,
}

impl Lettering {
    pub fn new(name: &'static str, fonts: usize, noise: bool) -> Lettering {
        Lettering { name, fonts: fonts.max(1) as i32, noise }
    }

    pub fn name(&self) -> &'static str {
        self.name
    }

    pub fn draw(&self, word: &str, streams: &mut Streams, rng: StreamId) -> Result<LetteringDrawing, Fault> {
        let upper = string::to_upper_case(word);
        let left = 4 + streams.next_int_below(rng, 12)?;
        let n = string::length(&upper);
        let mut letters = Vec::with_capacity(n);
        for _ in 0..n {
            let font = streams.next_int_below(rng, self.fonts)?;
            let size = 26 + streams.next_int_below(rng, 7)?;
            let bold = streams.next_boolean(rng);
            let slant = streams.next_int_below(rng, 3)? - 1;
            let lift = streams.next_int_below(rng, 7)? - 3;
            let turn = if self.noise { streams.next_int_below(rng, 31)? - 15 } else { 0 };
            let gap =
                if self.noise { streams.next_int_below(rng, 5)? - 1 } else { 1 + streams.next_int_below(rng, 6)? };
            letters.push(Letter { font, size, bold, slant, lift, turn, gap });
        }
        let mut d = LetteringDrawing {
            word: upper,
            left,
            letters,
            wave: 0,
            period: 1,
            phase: 0,
            lines: Vec::new(),
            specks: Vec::new(),
            holes: Vec::new(),
        };
        if self.noise {
            d.wave = 2 + streams.next_int_below(rng, 3)?;
            d.period = 30 + streams.next_int_below(rng, 41)?;
            d.phase = streams.next_int_below(rng, 360)?;
            for _ in 0..LINES {
                d.lines.push(streams.next_int_below(rng, 60)?);
                d.lines.push(streams.next_int_below(rng, sleep_image::HEIGHT as i32)?);
                d.lines.push(190 + streams.next_int_below(rng, 64)?);
                d.lines.push(streams.next_int_below(rng, sleep_image::HEIGHT as i32)?);
            }
            d.specks = points(streams, rng, SPECKS)?;
            d.holes = points(streams, rng, HOLES)?;
        }
        Ok(d)
    }
}

fn points(streams: &mut Streams, rng: StreamId, n: usize) -> Result<Vec<i32>, Fault> {
    let mut p = Vec::with_capacity(n * 2);
    for _ in 0..n {
        p.push(streams.next_int_below(rng, sleep_image::WIDTH as i32 - 1)?);
        p.push(streams.next_int_below(rng, sleep_image::HEIGHT as i32)?);
    }
    Ok(p)
}
