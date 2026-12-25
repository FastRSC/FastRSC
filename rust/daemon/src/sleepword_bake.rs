//! `fastrsc.tools.sleepwords.SleepwordBake`: bakes a set of prerendered sleep words, every word of a list drawn
//! `variants` times by a strategy, written as upstream's prerendered files into a data root's
//! `conf/server/data/sleepwords/`, from which `data-root-tool assemble --sleepwords` takes them; and writes the bots'
//! dictionary of a set.
//!
//! ```text
//! sleepword-bake bake <data root> <out> --strategy colourful --seed <n> [--words <file>] [--variants <n>] --custom-only
//! sleepword-bake hashes <sleepwords directory> <out.properties>
//! ```
//!
//! - `bake`: the fonts are the data root's `conf/server/fonts`, the words `--words`' or its `conf/server/words.list`,
//!   checked as `sleepword_words` is ([`sleepword_list`]). Each word's pictures come from its own stream under
//!   `--seed`, so a set is the same for the same seed, words and fonts, and the same as the Java tool's. Files are named
//!   `sleep_<word>_<strategy>_<k>.png`. The written directory is read back by upstream's loader
//!   ([`captcha::load_prerendered`]) and every file proven: its word, its bytes, its run-length image whole, and for a
//!   monochrome strategy (`plain`, `noisy`) that image the picture painted. Upstream's colourful picture is painted in
//!   the font OpenRSC ships alone ([`AwtPainter`]), another font refused; the monochrome ones in the fonts' outlines
//!   ([`LetteringPainter`]), a font whose outlines it does not read refused. A colourful set is refused without
//!   `--custom-only`, as an authentic client is shown only its white letters.
//! - `hashes`: per file whose name gives its word, `<hash>=<word>`, the hash the 32-bit FNV-1 of the file's bytes,
//!   which is what the custom client is sent (headless-bot-java's `HashDictResolver`, read from `OPENRSC_SLEEPWORDS`).
//!
//! A usage error exits 2; a refusal prints why and exits 1.

use fastrsc_server::player::captcha::{self, Prerendered};
use fastrsc_server::player::png::PngReader;
use fastrsc_server::player::sleep_painter::lettering::{self, LetteringPainter};
use fastrsc_server::player::sleep_painter::{self, AwtPainter};
use fastrsc_server::player::sleepword_strategies::LetteringDrawing;
use fastrsc_server::player::sleepword_strategy::{self, Strategy};
use fastrsc_server::player::{sleep_draws, sleep_image, sleepword_list};
use fastrsc_server::rng::Streams;
use std::collections::BTreeMap;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// The markers of a file whose word is unknown (CaptchaGenerator.java:113-114).
const UNKNOWN: [&str; 2] = ["!INCORRECT!", "!SUDDENLY-AWOKE!"];

/// What `bake` wrote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Baked {
    pub dir: PathBuf,
    pub words: usize,
    pub files: usize,
    pub bytes: u64,
}

impl Baked {
    /// `Baked.print`'s line: the bytes grouped by thousands, as `%,d` in an English locale.
    pub fn line(&self) -> String {
        format!(
            "{} files, {} words, {} bytes ({:.1} MB) in {}, each read back by upstream's loader and proven",
            self.files,
            self.words,
            grouped(self.bytes),
            self.bytes as f64 / 1e6,
            self.dir.display()
        )
    }
}

fn grouped(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// The command's exit status: 0 done, 1 refused, 2 a usage error.
pub fn run(args: &[String], out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let usage = |err: &mut dyn Write| {
        let _ = writeln!(
            err,
            "usage: SleepwordBake bake <data root> <out> --strategy {} --seed <n> [--words <file>] [--variants <1 to \
             1000>] [--custom-only]",
            sleepword_strategy::NAMES.join("|")
        );
        let _ = writeln!(err, "       SleepwordBake hashes <sleepwords directory> <out.properties>");
        2
    };
    if args.len() == 3 && args[0] == "hashes" {
        return match hashes(Path::new(&args[1]), Path::new(&args[2])) {
            Ok(n) => {
                let _ = writeln!(out, "{n} words written to {}", args[2]);
                0
            }
            Err(e) => {
                let _ = writeln!(err, "{e}");
                1
            }
        };
    }
    if args.len() < 3 || args[0] != "bake" {
        return usage(err);
    }
    let (mut strategy, mut seed, mut words, mut variants, mut custom_only) = (None, None, None, 1, false);
    let mut i = 3;
    while i < args.len() {
        let flag = args[i].as_str();
        if flag == "--custom-only" {
            custom_only = true;
            i += 1;
            continue;
        }
        let Some(value) = args.get(i + 1) else { return usage(err) };
        match flag {
            "--strategy" => strategy = Some(value.clone()),
            "--seed" => match value.parse::<i64>() {
                Ok(s) => seed = Some(s),
                Err(_) => return usage(err),
            },
            "--words" => words = Some(PathBuf::from(value)),
            "--variants" => match value.parse::<i32>() {
                Ok(v) => variants = v,
                Err(_) => return usage(err),
            },
            _ => return usage(err),
        }
        i += 2;
    }
    let (Some(strategy), Some(seed)) = (strategy, seed) else { return usage(err) };
    if !(1..=1000).contains(&variants) {
        return usage(err);
    }
    let settings = Bake { strategy, seed, words, variants: variants as usize, custom_only };
    match bake(Path::new(&args[1]), Path::new(&args[2]), &settings) {
        Ok(baked) => {
            let _ = writeln!(out, "{}", baked.line());
            0
        }
        Err(e) => {
            let _ = writeln!(err, "{e}");
            1
        }
    }
}

/// What a set is baked of.
pub struct Bake {
    pub strategy: String,
    pub seed: i64,
    /// The word list; none for the data root's `words.list`.
    pub words: Option<PathBuf>,
    pub variants: usize,
    pub custom_only: bool,
}

/// Bakes the set into `out`'s `conf/server/data/sleepwords/`, which must be new or empty. Every draw first, word by
/// word, each word on a stream of its own, as the Java tool draws them; the painting after, on every CPU.
pub fn bake(data_root: &Path, out: &Path, b: &Bake) -> Result<Baked, String> {
    let list_file = b.words.clone().unwrap_or_else(|| data_root.join("conf").join("server").join("words.list"));
    let list = sleepword_list::read_file(&list_file).map_err(|e| e.message)?;
    let mut streams = Streams::seeded(b.seed);
    streams.untracked();
    let font_dir = data_root.join("conf").join("server").join("fonts");
    let font_names = sleep_draws::font_names(&font_dir).unwrap_or_default();
    let sizes = sleep_draws::font_sizes(&mut streams, font_names.len()).map_err(fault)?;
    let strategy = sleepword_strategy::of(&b.strategy, font_names.len()).map_err(fault)?;
    if !strategy.monochrome() && !b.custom_only {
        return Err(format!(
            "a {} set shows an authentic client only its white letters, and one set serves every client: bake a \
             monochrome strategy, or pass --custom-only for a world only custom clients play on",
            b.strategy
        ));
    }
    let mut fonts = Vec::with_capacity(font_names.len());
    for name in &font_names {
        let file = font_dir.join(name);
        let bytes = std::fs::read(&file).map_err(|e| format!("{}: {e}", file.display()))?;
        if matches!(strategy, Strategy::Colourful) && !AwtPainter::paints_with(&bytes) {
            return Err(format!(
                "{}: this tool paints colourful sleep words in the RuneScape UF font alone, runescape_uf.ttf as \
                 OpenRSC ships it",
                file.display()
            ));
        }
        fonts.push(bytes);
    }
    let painter = match &strategy {
        Strategy::Colourful => Painter::Colourful(AwtPainter::new()),
        Strategy::Lettering(_) => Painter::Lettering(LetteringPainter::new(&fonts).map_err(fault)?),
    };
    let dir = real(&out.join("conf").join("server").join("data").join("sleepwords")).map_err(|e| e.to_string())?;
    make_empty(&dir)?;

    let mut drawings = BTreeMap::new();
    for (w, word) in list.iter().enumerate() {
        let rng = streams.stream("sleepword-bake", w as i64);
        for k in 0..b.variants {
            let name = format!("sleep_{word}_{}_{k}.png", strategy.name());
            let drawing = match &strategy {
                Strategy::Colourful => {
                    Drawing::Colourful(sleep_draws::draw(word, &mut streams, rng, sizes.len() as i32).map_err(fault)?)
                }
                Strategy::Lettering(l) => Drawing::Lettering(l.draw(word, &mut streams, rng).map_err(fault)?),
            };
            drawings.insert(name, (word.clone(), drawing));
        }
    }
    let painted = paint(&painter, &drawings, &sizes, &dir)?;

    // Read back as a world reads it, and proven file by file.
    let loaded = load(&dir)?;
    if loaded.len() != drawings.len() {
        return Err(format!("the loader read {} files of the {} written", loaded.len(), drawings.len()));
    }
    let mut bytes = 0u64;
    for p in &loaded {
        let word = drawings.get(&p.filename).map(|(w, _)| w);
        if word.is_none_or(|w| !p.know_the_correct_word || p.correct_word != *w) {
            return Err(format!("{}: the loader reads the word {}, not {word:?}", p.filename, p.correct_word));
        }
        let png = p.png.as_deref().unwrap_or_default();
        if std::fs::read(dir.join(&p.filename)).map_err(|e| e.to_string())? != png {
            return Err(format!("{}: the loader's bytes are not the file's", p.filename));
        }
        if sleep_image::length(&p.rle).map_err(fault)? != p.rle.len() as i32 {
            return Err(format!("{}: its run-length image is not the client's whole image", p.filename));
        }
        if strategy.monochrome()
            && painted.get(&p.filename).is_none_or(|white| sleep_image::decode(&p.rle).ok().as_ref() != Some(white))
        {
            return Err(format!("{}: an authentic client would not be shown the picture", p.filename));
        }
        bytes += png.len() as u64;
    }
    Ok(Baked { dir, words: list.len(), files: loaded.len(), bytes })
}

/// A word's draws, by the strategy's kind.
enum Drawing {
    Colourful(captcha::Drawing),
    Lettering(LetteringDrawing),
}

enum Painter {
    Colourful(AwtPainter),
    Lettering(LetteringPainter),
}

/// Paints and writes every picture, the names dealt out over as many threads as there are CPUs; returns each
/// monochrome picture's pixels, white where it is, by file name.
fn paint(
    painter: &Painter,
    drawings: &BTreeMap<String, (String, Drawing)>,
    sizes: &[i32],
    dir: &Path,
) -> Result<BTreeMap<String, Vec<bool>>, String> {
    let all: Vec<_> = drawings.iter().collect();
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    let share = all.len().div_ceil(threads).max(1);
    std::thread::scope(|s| {
        let jobs: Vec<_> = all
            .chunks(share)
            .map(|chunk| {
                s.spawn(move || -> Result<Vec<(String, Vec<bool>)>, String> {
                    let mut kept = Vec::new();
                    for (name, (_, drawing)) in chunk {
                        let png = match (painter, drawing) {
                            (Painter::Colourful(p), Drawing::Colourful(d)) => {
                                sleep_painter::png(&p.picture(sizes, d).map_err(fault)?)
                            }
                            (Painter::Lettering(p), Drawing::Lettering(d)) => {
                                let bits = p.bits(d).map_err(fault)?;
                                let png = lettering::png(&bits);
                                kept.push((name.to_string(), bits.white));
                                png
                            }
                            _ => return Err("a drawing painted by another strategy's painter".to_string()),
                        };
                        std::fs::write(dir.join(name), png)
                            .map_err(|e| format!("{}: {e}", dir.join(name).display()))?;
                    }
                    Ok(kept)
                })
            })
            .collect();
        let mut painted = BTreeMap::new();
        for j in jobs {
            painted.extend(j.join().map_err(|_| "a painter's thread panicked".to_string())??);
        }
        Ok(painted)
    })
}

/// `Captcha.loadPrerendered(dir, "!INCORRECT!", "!SUDDENLY-AWOKE!")`: every file of the directory as a world loads it.
fn load(dir: &Path) -> Result<Vec<Prerendered>, String> {
    let names = sleep_draws::font_names(dir).ok_or_else(|| format!("{}: not a directory", dir.display()))?;
    let files = names.into_iter().map(|n| (std::fs::read(dir.join(&n)).ok(), n)).map(|(b, n)| (n, b)).collect();
    captcha::load_prerendered(files, &UNKNOWN, &PngReader).map_err(fault)
}

/// Writes the bots' dictionary of `dir`: per file whose name gives its word, as upstream's loader reads it, the FNV-1
/// hash of its bytes and the word, by hash. Returns how many it wrote; refuses two files of one hash and different
/// words.
pub fn hashes(dir: &Path, out: &Path) -> Result<usize, String> {
    let mut dict: BTreeMap<u32, String> = BTreeMap::new();
    for p in load(dir)? {
        let Some(png) = p.png.as_deref().filter(|_| p.know_the_correct_word) else { continue };
        let before = dict.entry(fnv1(png)).or_insert_with(|| p.correct_word.clone());
        if *before != p.correct_word {
            return Err(format!("{} has the hash of a file of the word {before}", p.filename));
        }
    }
    let name = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let mut text = format!("# Sleep words by the FNV-1 hash of the bytes the custom client is sent: {name}\n");
    for (h, w) in &dict {
        text.push_str(&format!("{h}={w}\n"));
    }
    std::fs::write(out, text).map_err(|e| format!("{}: {e}", out.display()))?;
    Ok(dict.len())
}

/// headless-bot-java's `HashDictResolver.fnv1_32`: per byte, multiply by the prime, then xor.
pub fn fnv1(data: &[u8]) -> u32 {
    data.iter().fold(0x811c_9dc5u32, |h, &b| h.wrapping_mul(16_777_619) ^ u32::from(b))
}

/// Makes `dir` if it is missing; refuses one that holds anything.
fn make_empty(dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    if std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?.next().is_some() {
        return Err(format!("{} is not empty", dir.display()));
    }
    Ok(())
}

/// Where `path` is once its links are followed, whether or not all of it exists yet.
fn real(path: &Path) -> io::Result<PathBuf> {
    let absolute = std::path::absolute(path)?;
    let mut existing = absolute.as_path();
    while !existing.exists() {
        existing = existing.parent().unwrap_or(Path::new("/"));
    }
    let rest = absolute.strip_prefix(existing).map_err(io::Error::other)?.to_path_buf();
    Ok(existing.canonicalize()?.join(rest))
}

fn fault(f: fastrsc_server::fault::Fault) -> String {
    f.message.unwrap_or_else(|| f.exception.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fnv1_is_the_bots_hash() {
        assert_eq!(fnv1(b""), 0x811c_9dc5);
        assert_eq!(fnv1(b"a"), 0x050c_5d7e);
    }

    #[test]
    fn bytes_are_grouped_by_thousands() {
        assert_eq!(grouped(0), "0");
        assert_eq!(grouped(999), "999");
        assert_eq!(grouped(1000), "1,000");
        assert_eq!(grouped(4_215_330), "4,215,330");
    }

    #[test]
    fn a_lettering_without_a_font_and_a_colourful_set_for_every_client_are_refused() {
        let dir = std::env::temp_dir().join(format!("sleepword-bake-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("conf/server")).unwrap();
        std::fs::write(dir.join("conf/server/words.list"), "apple\n").unwrap();
        let b = Bake { strategy: "plain".to_string(), seed: 1, words: None, variants: 1, custom_only: false };
        let refused = bake(&dir, &dir.join("out"), &b).unwrap_err();
        assert!(refused.contains("depends on the host"), "{refused}");
        let b = Bake { strategy: "colourful".to_string(), ..b };
        assert!(bake(&dir, &dir.join("out"), &b).unwrap_err().contains("--custom-only"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
