//! Upstream's `CaptchaGenerator` (util/rsc/CaptchaGenerator.java) for one world (`fastrsc.server.player.Captcha`):
//! the word a moderator queued for the player when there is one, else a sleep word drawn from the prerendered images
//! when the data root has them, else for the custom client a word of `words.list` drawn and rendered as upstream
//! renders it and for an authentic client the fixed "asleep"; every draw on (sleepword, player).
//!
//! The Java paints a generated word with AWT: its fonts' glyphs, its fills and its PNG writer. Every draw a picture
//! takes is made here, in its order; the painting from those draws is a [`Painter`]'s, and a picture file is read by
//! a [`Reader`].

use super::sleep_draws;
use super::sleep_image::{HEIGHT, WIDTH};
use super::sleep_words::{Ready, SleepWords};
use super::sleepword_cache::SleepwordCache;
use super::sleepword_settings::SleepwordSettings;
use super::sleepword_strategy::{self, Drawn, Strategy};
use crate::fault::{Fault, Kind};
use crate::model::{GameWorld, PlayerId};
use crate::protocol::outbox::Pending;
use fastrsc_java::string;
use std::cell::RefCell;
use std::rc::Rc;

/// `PrerenderedSleepword` (PrerenderedSleepword.java:6-19): a file's name, the word its name gives, the file's
/// bytes, which the custom client is sent, none for a file that could not be read, and its run-length image, which
/// an authentic client is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Prerendered {
    pub filename: String,
    pub correct_word: String,
    pub know_the_correct_word: bool,
    pub png: Option<Vec<u8>>,
    pub rle: Vec<u8>,
}

/// The sleep word a moderator queued for a player and who queued it (`Player.queuedSleepword`,
/// `queuedSleepwordSender`, Player.java:144-145), which content's view of the player holds (`::queuesleepword`,
/// Moderator.java:1100-1148).
pub trait Queue {
    /// The queued word; none for none.
    fn queued(&self) -> Option<Rc<Prerendered>>;

    fn clear_queued(&self);

    /// `queuedSleepwordSender.message`; nothing when it fails, the moderator having logged out.
    fn tell_queuer(&self, world: &mut GameWorld, line: &str) -> Result<(), Fault>;

    /// `queuedSleepwordSender.playerServerMessage(MessageType.QUEST, …)`, failing as quietly.
    fn tell_queuer_quest(&self, world: &mut GameWorld, line: &str) -> Result<(), Fault>;
}

/// A generated word's draws, per letter: the colour's and the font's index, the baseline, the gap after it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Drawing {
    pub word: String,
    pub colour: Vec<i32>,
    pub font: Vec<i32>,
    pub baseline: Vec<i32>,
    pub gap: Vec<i32>,
}

/// A picture as `BufferedImage.getRGB` reads one: its ARGB pixels, row after row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    pub width: usize,
    pub height: usize,
    pub argb: Vec<i32>,
}

/// What paints a generated word from its draws: the Java's AWT.
pub trait Painter {
    /// The client's bytes of the picture `drawn` makes: the custom client's PNG as the JDK writes it
    /// (`Captcha.render`, `SleepImage.png`), an authentic client's run-length image of it
    /// (`SleepImage.runLength`).
    fn paint(&self, drawn: &Drawn, custom: bool) -> Result<Vec<u8>, Fault>;
}

/// What reads a picture file as `ImageIO.read` does; none for a file that is no image.
pub trait Reader {
    fn read(&self, file: &[u8]) -> Result<Option<Picture>, Fault>;
}

/// No reader: a file refuses as not built.
pub struct NoReader;

impl Reader for NoReader {
    fn read(&self, _file: &[u8]) -> Result<Option<Picture>, Fault> {
        Err(Fault::not_built("Captcha.runLength: ImageIO's readers are not built"))
    }
}

/// The bytes the JDK's `ImageIO.write(image, "PNG", out)` gives `makeColourfulRSCLCaptcha`'s 245 by 40 picture
/// (CaptchaGenerator.java:337-361) when it is all black, as `Captcha.Png` writes them: the signature; IHDR of 8-bit
/// RGB, not interlaced; the rows each with filter 0, deflated by zlib at its level 4 into one IDAT; IEND.
pub const BLANK: [u8; 108] = [
    137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 245, 0, 0, 0, 40, 8, 2, 0, 0, 0, 169, 115,
    43, 195, 0, 0, 0, 51, 73, 68, 65, 84, 120, 94, 237, 193, 129, 0, 0, 0, 0, 195, 160, 249, 83, 159, 224, 6, 85, 1, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 192, 55, 115, 0, 0, 1, 153, 131, 40,
    98, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
];

pub struct Captcha {
    words: Vec<String>,
    /// The data root's font files, in file-name order: whether each loaded (reference CaptchaGenerator.java:403-416).
    fonts: Vec<bool>,
    prerendered: Vec<Rc<Prerendered>>,
    special: Vec<Rc<Prerendered>>,
    /// The fonts' sizes and the key generation they were drawn under.
    sized: RefCell<Option<(i32, Rc<Vec<i32>>)>>,
    settings: SleepwordSettings,
    /// The strategy of a generated word for the custom client, and for an authentic one; none for upstream's.
    custom: Option<Strategy>,
    authentic: Option<Strategy>,
    /// Where generated pictures are kept and taken again; none for none.
    cache: Option<SleepwordCache>,
    painter: Box<dyn Painter>,
}

impl Captcha {
    /// A world's sleep words from what its data root holds: `words`, the word list as `sleepwords` names it
    /// ([`super::sleepword_list::read`], else [`sleep_draws::words`]); `fonts`, whether each file of
    /// `conf/server/fonts` loaded, in file-name order; `prerendered` and `special`, the lists the conf asks for
    /// (Server.java:391-401, [`load_prerendered`]), empty where it asks for none.
    pub fn new(
        words: Vec<String>,
        fonts: Vec<bool>,
        prerendered: Vec<Prerendered>,
        special: Vec<Prerendered>,
        sleepwords: SleepwordSettings,
        painter: Box<dyn Painter>,
    ) -> Result<Captcha, Fault> {
        let loaded = fonts.iter().filter(|&&f| f).count();
        // Upstream's colourful picture is drawn as a strategy too when the cache keeps it.
        let custom = match sleepwords.custom_strategy.as_deref().or(sleepwords.cache.as_ref().map(|_| "colourful")) {
            Some(name) => Some(sleepword_strategy::of(name, loaded)?),
            None => None,
        };
        let authentic = match sleepwords.authentic_strategy.as_deref() {
            Some(name) => Some(sleepword_strategy::of(name, loaded)?),
            None => None,
        };
        let cache = sleepwords.cache.as_ref().map(|_| SleepwordCache::new(sleepwords.cache_variants));
        Ok(Captcha {
            words,
            fonts,
            prerendered: prerendered.into_iter().map(Rc::new).collect(),
            special: special.into_iter().map(Rc::new).collect(),
            sized: RefCell::new(None),
            settings: sleepwords,
            custom,
            authentic,
            cache,
            painter,
        })
    }

    /// With the pictures a cache directory holds, in place of a cache that holds none.
    pub fn kept(mut self, cache: SleepwordCache) -> Captcha {
        self.cache = Some(cache);
        self
    }

    /// Whether no word this world sends is painted: its sleepers draw from prerendered pictures, or every word of
    /// its list has every variant of each strategy's picture kept on disk.
    pub fn paints_none(&self) -> bool {
        if !self.prerendered.is_empty() {
            return true;
        }
        let Some(cache) = &self.cache else {
            return false;
        };
        [&self.custom, &self.authentic]
            .into_iter()
            .flatten()
            .all(|strategy| self.words.iter().all(|word| cache.full(strategy.name(), word)))
    }

    /// The fonts' sizes under the world's current key (rng-streams §5): font i, in file-name order, sized
    /// `25 + nextInt(11)` from draw 0 of (captcha-font, i), at the first generated word under each key, and kept
    /// until the key changes (reference CaptchaGenerator.java:418-447).
    fn sizes(&self, world: &mut GameWorld) -> Result<Rc<Vec<i32>>, Fault> {
        let generation = world.streams.generation();
        let mut sized = self.sized.borrow_mut();
        match &*sized {
            Some((g, sizes)) if *g == generation => Ok(sizes.clone()),
            _ => {
                let sizes = Rc::new(sleep_draws::font_sizes(&mut world.streams, self.fonts.len())?);
                *sized = Some((generation, sizes.clone()));
                Ok(sizes)
            }
        }
    }

    /// A generated word drawn by `strategy`, or taken from the cache: the word drawn as upstream draws it, then the
    /// strategy's draws, then the cache's. Another strategy than upstream's, or upstream's for an authentic client,
    /// is a deliberate deviation (design §2, D-sleepword-strategies): upstream draws its colourful picture for the
    /// custom client and sends an authentic one its fixed "asleep" (CaptchaGenerator.java:77-87).
    fn generated(
        &self,
        world: &mut GameWorld,
        p: PlayerId,
        rng: crate::rng::StreamId,
        strategy: &Strategy,
        custom: bool,
    ) -> Result<Box<dyn Pending>, Fault> {
        let word = self.word(world, p, rng)?;
        let drawn = match strategy {
            Strategy::Colourful => {
                let sizes = self.sizes(world)?;
                let drawing = sleep_draws::draw(&word, &mut world.streams, rng, sizes.len() as i32)?;
                Drawn::Colourful { sizes, drawing }
            }
            Strategy::Lettering(l) => Drawn::Lettering(l.draw(&word, &mut world.streams, rng)?),
        };
        if let Some(cache) = &self.cache {
            return cache.serve(strategy.name(), &word, &drawn, &mut world.streams, rng, custom, &*self.painter);
        }
        Ok(Box::new(Ready(self.painter.paint(&drawn, custom)?)))
    }

    /// The word drawn from the list, kept on the player.
    fn word(&self, world: &mut GameWorld, p: PlayerId, rng: crate::rng::StreamId) -> Result<String, Fault> {
        let word = self.words[sleep_draws::word_index(&mut world.streams, rng, self.words.len())?].clone();
        world.player_mut(p).sleepword = Some(word.clone());
        Ok(word)
    }
}

impl SleepWords for Captcha {
    fn using_prerendered(&self) -> bool {
        !self.prerendered.is_empty()
    }

    fn using_special(&self) -> bool {
        !self.special.is_empty()
    }

    fn prerendered(&self, index: i32) -> Result<Rc<Prerendered>, Fault> {
        usize::try_from(index).ok().and_then(|i| self.prerendered.get(i)).cloned().ok_or_else(|| {
            Fault::new(
                Kind::Runtime,
                "java.lang.IndexOutOfBoundsException",
                Some(format!("Index {index} out of bounds for length {}", self.prerendered.len())),
            )
        })
    }

    fn prerendered_list(&self) -> &[Rc<Prerendered>] {
        &self.prerendered
    }

    fn special(&self) -> &[Rc<Prerendered>] {
        &self.special
    }

    /// `CaptchaGenerator.generateCaptcha` (CaptchaGenerator.java:49-88): the image's bytes, a custom client's the
    /// file's and an authentic client's the run-length image; the word or the image's index kept on the player, a
    /// generated word's index by [`sleep_draws::word_index`]. A queued word is sent as it is, nothing drawn and
    /// nothing kept, and its moderator told (CaptchaGenerator.java:52-63).
    fn generate_later(&self, world: &mut GameWorld, p: PlayerId) -> Result<Box<dyn Pending>, Fault> {
        let player = world.player(p);
        let (hash, custom) = (player.username_hash, player.profile.custom_sleep_captcha);
        let rng = world.streams.stream("sleepword", hash);
        let queue = sleep_draws::queue(world, p);
        let sent = |word: &Prerendered| -> Result<Box<dyn Pending>, Fault> {
            let bytes = if custom { word.png.clone().ok_or_else(Fault::null_pointer)? } else { word.rle.clone() };
            Ok(Box::new(Ready(bytes)))
        };
        if !self.prerendered.is_empty() || (queue.is_some() && !self.special.is_empty()) {
            if let Some(queue) = queue {
                let line = format!("{} is now seeing your queued sleepword...", world.player(p).username);
                queue.tell_queuer(world, &line)?;
                return sent(&*queue.queued().ok_or_else(Fault::null_pointer)?);
            }
            let index = world.streams.next_int_below(rng, self.prerendered.len() as i32)?;
            world.player_mut(p).prerendered_sleepword_index = index;
            return sent(&self.prerendered[index as usize]);
        }
        if let Some(strategy) = if custom { &self.custom } else { &self.authentic } {
            return self.generated(world, p, rng, strategy, custom);
        }
        if !custom {
            // CaptchaGenerator.java:76-81: the fixed image of "asleep", nothing drawn.
            world.player_mut(p).sleepword = Some("asleep".to_string());
            return Ok(Box::new(Ready(sleep_draws::ASLEEP.to_vec())));
        }
        let word = self.word(world, p, rng)?;
        let sizes = self.sizes(world)?;
        let drawing = sleep_draws::draw(&word, &mut world.streams, rng, sizes.len() as i32)?;
        Ok(Box::new(Ready(self.painter.paint(&Drawn::Colourful { sizes, drawing }, true)?)))
    }

    fn checks_generated(&self) -> bool {
        self.settings.check_generated
    }
}

/// A world's sleep words as the Java's `JvmPlatform` makes them (JvmPlatform.java:50-53): `Captcha`, painting with
/// AWT's text ([`super::sleep_painter::AwtPainter`]). A world that would have a picture painted that this server does
/// not paint is refused, a [`ConfigException`] saying what it needs: a font of `conf/server/fonts` other than the
/// one the painter's glyphs were baked from, a strategy other than the colourful one, or a cache that does not hold
/// every picture. `log` takes the cache's line.
#[cfg(feature = "host")]
pub fn sleep_words(
    world: &GameWorld,
    data_root: &std::path::Path,
    sleepwords: &SleepwordSettings,
    log: &mut dyn FnMut(String),
) -> Result<Box<dyn SleepWords>, fastrsc_world::config::ConfigException> {
    use super::sleep_painter::AwtPainter;
    use fastrsc_world::config::ConfigException;
    let server = data_root.join("conf").join("server");
    // A word list of the operator's, a deliberate deviation (design §2, D-sleepword-words): else words.list.
    let words = if sleepwords.words.is_some() {
        super::sleepword_list::read_file(&sleepwords.words_file(data_root))?
    } else {
        let file = server.join("words.list");
        sleep_draws::read_words(&file).map_err(|e| ConfigException::new(format!("{}: {e}", file.display())))?
    };
    let font_dir = server.join("fonts");
    let font_names = sleep_draws::font_names(&font_dir).unwrap_or_default();
    // Each file counts as loaded: one that is not the painter's font refuses the world before a draw counts it.
    let fonts = vec![true; font_names.len()];
    let game = &world.config.game;
    let load = |on: bool, dir: &str, markers: &[&str]| -> Result<Vec<Prerendered>, ConfigException> {
        let dir = server.join("data").join(dir);
        let Some(names) = sleep_draws::font_names(&dir).filter(|_| on) else {
            return Ok(Vec::new());
        };
        let files = names.into_iter().map(|name| (std::fs::read(dir.join(&name)).ok(), name)).map(|(b, n)| (n, b));
        load_prerendered(files.collect(), markers, &super::png::PngReader)
            .map_err(|e| ConfigException::new(format!("{}: {}", dir.display(), e.message.unwrap_or_default())))
    };
    let prerendered = load(game.load_prerendered_sleepwords, "sleepwords", &["!INCORRECT!", "!SUDDENLY-AWOKE!"])?;
    let special = load(game.load_special_prerendered_sleepwords, "specialsleepwords", &["!ACCEPTANY!"])?;
    let mut captcha = Captcha::new(words, fonts, prerendered, special, sleepwords.clone(), Box::new(AwtPainter::new()))
        .map_err(|e| ConfigException::new(e.message.unwrap_or_default()))?;
    if let Some(dir) = sleepwords.cache_dir(data_root) {
        let (cache, found) = SleepwordCache::open(
            &dir,
            sleepwords.cache_variants,
            sleepwords.cache_files,
            Box::new(super::png::PngReader),
        )?;
        log(found);
        captcha = captcha.kept(cache);
    }
    if captcha.paints_none() {
        return Ok(Box::new(captcha));
    }
    if captcha.cache.is_some() {
        return Err(ConfigException::new(
            "this server writes no picture to a sleepword_cache: name one that holds every variant of every word's \
             picture, or none"
                .to_string(),
        ));
    }
    if let Some(strategy) =
        [&captcha.custom, &captcha.authentic].into_iter().flatten().find(|s| !matches!(s, Strategy::Colourful))
    {
        return Err(ConfigException::new(format!(
            "this server paints no {} sleep word's picture: name the colourful strategy, or none",
            strategy.name()
        )));
    }
    for name in &font_names {
        let file = font_dir.join(name);
        if !std::fs::read(&file).is_ok_and(|bytes| AwtPainter::paints_with(&bytes)) {
            return Err(ConfigException::new(format!(
                "{}: this server paints sleep words in the RuneScape UF font alone, runescape_uf.ttf as OpenRSC ships it",
                file.display()
            )));
        }
    }
    Ok(Box::new(captcha))
}

/// `loadPrerenderedCaptchas` and `loadSpecialPrerenderedCaptchas` (CaptchaGenerator.java:90-186): every file of the
/// directory, sorted by name, its word from its name: `sleep_<word>_…`, a word holding one of `unknown_markers`
/// unknown (`!INCORRECT!` or `!SUDDENLY-AWOKE!`, :113-114; `!ACCEPTANY!` of a special one, :165); a name without
/// that shape is the word itself, its four-character extension dropped. The order is the names', so every file
/// system draws the same images; a deliberate deviation (design §2, U90).
///
/// `files` are the directory's names, each with its bytes, none for a file that could not be read.
pub fn load_prerendered(
    mut files: Vec<(String, Option<Vec<u8>>)>,
    unknown_markers: &[&str],
    reader: &dyn Reader,
) -> Result<Vec<Prerendered>, Fault> {
    files.sort_by(|a, b| string::compare_to(&a.0, &b.0).cmp(&0));
    let mut out = Vec::with_capacity(files.len());
    for (name, png) in files {
        let units: Vec<u16> = name.encode_utf16().collect();
        let end_of_word = units.iter().skip(6).position(|&u| u == u16::from(b'_')).map(|i| i + 6);
        let (correct_word, know_the_word) = match end_of_word {
            None => {
                if units.len() < 4 {
                    return Err(Fault::new(
                        Kind::Runtime,
                        "java.lang.StringIndexOutOfBoundsException",
                        Some(format!("begin 0, end {}, length {}", units.len() as i32 - 4, units.len())),
                    ));
                }
                (String::from_utf16_lossy(&units[..units.len() - 4]), true)
            }
            Some(end) => {
                let candidate = String::from_utf16_lossy(&units[6..end]);
                if unknown_markers.iter().any(|m| candidate.contains(m)) {
                    ("-null-".to_string(), false)
                } else {
                    (candidate, true)
                }
            }
        };
        // A file that cannot be read, or is no image, is the blank one (CaptchaGenerator.java:249-251).
        let mut picture = match &png {
            Some(bytes) => reader.read(bytes)?,
            None => None,
        };
        let rle = run_length(picture.as_mut())?;
        out.push(Prerendered { filename: name, correct_word, know_the_correct_word: know_the_word, png, rle });
    }
    Ok(out)
}

/// The last column, which the authentic client draws wrongly unless it is one colour (CaptchaGenerator.java:257, :302).
const BUGGY_COLUMN: usize = 254;

/// `imageFileToRLE` (CaptchaGenerator.java:209-296) of a picture already read: its top left 255 by 40 taken, a pixel
/// set where its ARGB as an int is above -5000, so near white and opaque, or at all transparent; then run lengths, a
/// byte each: the first row's runs of clear and set pixels in turn, starting clear, and for each later row the count
/// of pixels equal to the one above between each two that differ. None is the blank image (:249-251). The picture's
/// last column is made one colour in place.
pub fn run_length(picture: Option<&mut Picture>) -> Result<Vec<u8>, Fault> {
    let mut image = vec![false; WIDTH * HEIGHT];
    if let Some(read) = picture {
        resize_sanitize(read)?;
        for y in 0..read.height.min(HEIGHT) {
            for x in 0..read.width.min(WIDTH) {
                image[y * WIDTH + x] = read.argb[y * read.width + x] > -5000;
            }
        }
    }
    let mut out = Vec::new();
    let mut last_colour = false;
    let mut length = 0u8;
    for &pixel in &image[..WIDTH] {
        if pixel == last_colour {
            length += 1;
        } else {
            out.push(length);
            length = 1;
            last_colour = !last_colour;
        }
    }
    out.push(length);
    for y in 1..HEIGHT {
        length = 0;
        for x in 0..WIDTH {
            if image[y * WIDTH + x] == image[(y - 1) * WIDTH + x] {
                length += 1;
            } else {
                out.push(length);
                length = 0;
            }
        }
        out.push(length);
    }
    Ok(out)
}

/// `resizeSanitize` (CaptchaGenerator.java:298-329): an image of up to 260 by 45 is kept, its last column made the
/// colour of that column's top pixel when it reaches it; a larger one AWT scales smoothly to 254 by 40, which is not
/// built.
fn resize_sanitize(img: &mut Picture) -> Result<(), Fault> {
    if img.width > 260 || img.height > 45 {
        return Err(Fault::not_built("Captcha.resizeSanitize: AWT's smooth scaling of a larger picture is not built"));
    }
    if img.width > BUGGY_COLUMN && img.height > 0 {
        let top_row_colour = img.argb[BUGGY_COLUMN];
        for y in 1..img.height {
            img.argb[y * img.width + BUGGY_COLUMN] = top_row_colour;
        }
    }
    Ok(())
}
