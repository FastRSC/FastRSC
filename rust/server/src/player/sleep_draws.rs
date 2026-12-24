//! What `CaptchaGenerator` draws and reads before it paints (`fastrsc.server.player.SleepDraws`): the same for every
//! [`super::sleep_words::SleepWords`].

use super::captcha::{Drawing, Queue};
use crate::fault::Fault;
use crate::model::{GameWorld, PlayerId};
use crate::rng::{StreamId, Streams};
use fastrsc_java::string;
use std::rc::Rc;

/// The colours a generated word's letters are drawn in (CaptchaGenerator.java:37-47): `Captcha`'s seven.
pub const COLOURS: i32 = 7;

/// CaptchaGenerator.java:81: the word "asleep" in the authentic client's run-length image format, 424 bytes.
pub const ASLEEP: [u8; 424] = [
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 42, 0, 0, 64, 0, 0, 0, 5, 0, 0, 0, 0, 0, 0, 0, 0, 15,
    0, 0, 0, 109, 41, 3, 0, 0, 0, 0, 63, 0, 0, 0, 0, 18, 0, 0, 0, 0, 0, 4, 0, 0, 106, 44, 5, 0, 16, 64, 0, 0, 13, 105,
    40, 2, 1, 0, 0, 0, 0, 15, 0, 0, 42, 0, 0, 0, 4, 0, 0, 0, 0, 0, 0, 0, 0, 6, 8, 0, 0, 0, 4, 104, 21, 0, 0, 0, 14, 2,
    7, 0, 10, 0, 0, 22, 0, 0, 0, 0, 0, 0, 0, 14, 27, 0, 0, 0, 0, 4, 108, 69, 25, 0, 0, 0, 0, 0, 0, 15, 29, 107, 20, 4,
    36, 6, 185, 19, 2, 2, 13, 28, 21, 0, 0, 0, 0, 160, 17, 0, 23, 20, 0, 3, 26, 0, 0, 0, 0, 0, 0, 153, 20, 0, 0, 2, 13,
    3, 0, 20, 52, 0, 0, 0, 0, 0, 0, 0, 8, 2, 9, 107, 22, 2, 13, 5, 0, 0, 0, 68, 8, 16, 0, 0, 0, 3, 104, 15, 0, 2, 5,
    14, 0, 0, 0, 70, 23, 0, 0, 0, 0, 6, 105, 18, 3, 2, 18, 0, 0, 2, 16, 2, 16, 2, 29, 0, 0, 0, 0, 0, 0, 0, 21, 106, 13,
    0, 7, 24, 27, 13, 0, 0, 0, 0, 24, 24, 0, 0, 0, 0, 107, 17, 32, 24, 0, 17, 0, 0, 0, 0, 0, 38, 0, 0, 0, 0, 112, 11,
    0, 4, 0, 0, 2, 24, 2, 16, 2, 3, 0, 59, 2, 116, 20, 0, 49, 0, 0, 15, 0, 0, 0, 0, 20, 140, 9, 0, 3, 0, 0, 21, 7, 20,
    9, 16, 0, 0, 0, 0, 0, 155, 12, 0, 3, 0, 20, 0, 0, 0, 0, 22, 10, 40, 0, 0, 0, 0, 0, 0, 0, 129, 19, 0, 0, 22, 0, 3,
    16, 7, 0, 0, 178, 7, 0, 1, 0, 12, 13, 0, 0, 0, 0, 4, 0, 22, 0, 0, 181, 7, 16, 18, 0, 0, 0, 20, 0, 0, 0, 48, 0, 0,
    0, 0, 0, 0, 129, 8, 0, 12, 92, 0, 0, 0, 17, 2, 115, 22, 66, 0, 0, 0, 0, 20, 22, 0, 0, 115, 94, 0, 0, 0, 0, 0, 0, 0,
    153, 255, 86, 0, 0, 0, 0, 0, 0, 0, 161, 22, 71, 0, 0, 0, 0, 0, 0, 0, 153,
];

/// A generated word's index, drawn over one more than the list holds
/// (CaptchaGenerator.java:83, `random` being inclusive, DataConversions.java:493-494), and drawn
/// again while it is past the list, a deliberate deviation (design §2, U13).
/// Every draw within the list keeps its word.
pub fn word_index(streams: &mut Streams, rng: StreamId, size: usize) -> Result<usize, Fault> {
    let size = size as i32;
    loop {
        let index = streams.next_int_below(rng, size + 1)?;
        if index != size {
            return Ok(index as usize);
        }
    }
}

/// The draws `makeColourfulRSCLCaptcha` makes as it draws (CaptchaGenerator.java:337-361), in its order.
pub fn draw(word: &str, streams: &mut Streams, rng: StreamId, fonts: i32) -> Result<Drawing, Fault> {
    let n = string::length(word);
    let mut d = Drawing {
        word: word.to_string(),
        colour: Vec::with_capacity(n),
        font: Vec::with_capacity(n),
        baseline: Vec::with_capacity(n),
        gap: Vec::with_capacity(n),
    };
    for _ in 0..n {
        d.colour.push(streams.next_int_below(rng, COLOURS)?);
        d.font.push(streams.next_int_below(rng, fonts)?);
        d.baseline.push(25 + streams.next_int_below(rng, 11)?);
        d.gap.push(5 + streams.next_int_below(rng, 6)?);
    }
    Ok(d)
}

/// The sizes of `fonts` fonts under `streams`' key (rng-streams §5): font i, in file-name order, sized
/// `25 + nextInt(11)` from draw 0 of (captcha-font, i) (reference CaptchaGenerator.java:418-447).
pub fn font_sizes(streams: &mut Streams, fonts: usize) -> Result<Vec<i32>, Fault> {
    let mut sizes = Vec::with_capacity(fonts);
    for i in 0..fonts {
        sizes.push(25 + streams.once("captcha-font", i as i64).next_int_below(streams, 11)?);
    }
    Ok(sizes)
}

/// `loadFonts`' files (CaptchaGenerator.java:376-386), sorted by name; none when the directory is missing.
#[cfg(feature = "host")]
pub fn font_names(dir: &std::path::Path) -> Option<Vec<String>> {
    let mut names: Vec<String> =
        std::fs::read_dir(dir).ok()?.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    names.sort_by(|a, b| string::compare_to(a, b).cmp(&0));
    Some(names)
}

/// `loadFonts`' word list (CaptchaGenerator.java:368-375): every line; none when the file is missing.
#[cfg(feature = "host")]
pub fn read_words(file: &std::path::Path) -> std::io::Result<Vec<String>> {
    if !file.is_file() {
        return Ok(Vec::new());
    }
    let text =
        String::from_utf8(std::fs::read(file)?).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    Ok(words(&text))
}

/// A word list's lines as `BufferedReader.readLine` reads them: ended by `\n`, `\r` or `\r\n`, the end of the text
/// ending the last.
pub fn words(text: &str) -> Vec<String> {
    string::lines(text).into_iter().map(str::to_string).collect()
}

/// The player's queue while it holds a word; none otherwise.
pub fn queue(world: &GameWorld, p: PlayerId) -> Option<Rc<dyn Queue>> {
    world.sleep.as_ref()?.queue(p).filter(|q| q.queued().is_some())
}
