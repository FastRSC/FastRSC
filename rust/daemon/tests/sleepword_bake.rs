//! `sleepword-bake bake` of the monochrome strategies writes the Java `SleepwordBake`'s bytes: every word of the test
//! data root's list, both variants of seed 7, plain and noisy, as tests/vectors/LetteringVectors.java's Java painted
//! them, file for file, and each first variant's run-length image as the Java converts the picture. Needs the test data
//! root (`FASTRSC_DATA_ROOT`).

#[path = "../../world/tests/common/mod.rs"]
mod common;

use fastrsc_daemon::sleepword_bake::{self, Bake};
use fastrsc_server::player::captcha;
use fastrsc_server::player::png::PngReader;
use std::collections::HashMap;
use std::io::Read;
use std::path::Path;

fn vectors() -> String {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/vectors/sleep-lettering.txt.gz");
    let mut text = String::new();
    flate2::read::GzDecoder::new(std::fs::File::open(&file).expect("sleep-lettering.txt.gz"))
        .read_to_string(&mut text)
        .expect("sleep-lettering.txt.gz");
    text
}

fn crc(b: &[u8]) -> String {
    format!("{:08x}", fastrsc_java::zip::crc32(0, b))
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// Bakes `kind` into a fresh directory; the files' bytes and run-length images by name.
fn baked(root: &Path, kind: &str) -> HashMap<String, (Vec<u8>, Vec<u8>)> {
    let out = std::env::temp_dir().join(format!("sleepword-bake-{kind}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&out);
    let b = Bake { strategy: kind.to_string(), seed: 7, words: None, variants: 2, custom_only: false };
    let done = sleepword_bake::bake(root, &out, &b).unwrap_or_else(|e| panic!("{kind}: {e}"));
    assert_eq!((done.words, done.files), (6562, 6562 * 2), "{kind}");
    let dir = out.join("conf/server/data/sleepwords");
    let files = std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .map(|e| (e.file_name().to_string_lossy().into_owned(), std::fs::read(e.path()).ok()))
        .collect();
    let loaded = captcha::load_prerendered(files, &["!INCORRECT!", "!SUDDENLY-AWOKE!"], &PngReader).unwrap();
    std::fs::remove_dir_all(&out).unwrap();
    loaded.into_iter().map(|p| (p.filename, (p.png.unwrap_or_default(), p.rle))).collect()
}

#[test]
fn a_monochrome_set_is_the_java_bakes_file_for_file() {
    let Some(root) = common::data_root() else { return };
    let text = vectors();
    let mut sets = HashMap::new();
    let (mut words, mut full) = (0, 0);
    for line in text.lines() {
        let f: Vec<&str> = line.split('\t').collect();
        let kind = match f[0] {
            "word" => f[3],
            "full" => f[2],
            other => panic!("a line of kind {other}"),
        };
        let set = sets.entry(kind.to_string()).or_insert_with(|| baked(&root, kind));
        match f[0] {
            "word" => {
                for (k, want) in f[4].split(',').enumerate() {
                    let (png, _) = &set[&format!("sleep_{}_{kind}_{k}.png", f[2])];
                    assert_eq!(crc(png), want, "{kind} {} variant {k}", f[2]);
                }
                let (_, rle) = &set[&format!("sleep_{}_{kind}_0.png", f[2])];
                assert_eq!(crc(rle), f[5], "{kind} {}'s run-length image", f[2]);
                words += 1;
            }
            _ => {
                let index: usize = f[1].parse().unwrap();
                let word = text.lines().find_map(|l| {
                    let w: Vec<&str> = l.split('\t').collect();
                    (w[0] == "word" && w[1].parse() == Ok(index)).then(|| w[2].to_string())
                });
                let (png, _) = &set[&format!("sleep_{}_{kind}_0.png", word.expect("the full picture's word"))];
                assert_eq!(hex(png), f[3], "{kind} word {index}");
                full += 1;
            }
        }
    }
    assert_eq!((sets.len(), words, full), (2, 6562 * 2, 8));
}
