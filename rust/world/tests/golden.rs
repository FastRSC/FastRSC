//! The world image of each realm against the Java loaders': `dump` here writes the text the Java module's `ImageDump`
//! writes (`:world:dumpImage`, into `world/build/world-golden`, their hashes in `golden/SHA256SUMS`),
//! and each realm's must be the same bytes. So must each damaged data root's of the Java module's `damage.tsv`: a
//! copy of a data root with files cut short, edited or missing, whose dump is what the loaders make of it, or the
//! exception that stops the boot.
//!
//! The data root, upstream's server directory and the dumps are read from outside the checkout (`common`): a missing
//! one fails the test, unless `FASTRSC_PUBLIC=true` skips it.

mod common;

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use fastrsc_world::dump::{REALMS, dump, dump_or_error};
use fastrsc_world::io::gzip;

const SUMS: &str = include_str!("golden/SHA256SUMS");

/// The hash committed for `<realm>.txt`.
fn committed(realm: &str) -> &'static str {
    let name = format!("{realm}.txt");
    SUMS.lines()
        .find_map(|l| l.split_once("  ").filter(|(_, file)| *file == name).map(|(hash, _)| hash))
        .unwrap_or_else(|| panic!("no hash of {name} in golden/SHA256SUMS"))
}

fn first_difference(ours: &str, theirs: &str) -> String {
    for (i, (a, b)) in ours.lines().zip(theirs.lines()).enumerate() {
        if a != b {
            let cut = |s: &str| s.chars().take(300).collect::<String>();
            return format!("line {}:\n  rust: {}\n  java: {}", i + 1, cut(a), cut(b));
        }
    }
    format!("{} lines here, {} in Java's", ours.lines().count(), theirs.lines().count())
}

/// `ours` against the Java dump of `name`, which must be the one the committed hash names.
fn compare(name: &str, ours: &str, golden: &Path) -> Result<(), String> {
    let file = golden.join(format!("{name}.txt.gz"));
    let compressed = std::fs::read(&file).map_err(|e| format!("no Java dump {}: {e}", file.display()))?;
    let theirs = gzip::read(&compressed).map_err(|e| format!("{}: {e}", file.display()))?;
    if committed(name) != common::sha256(&theirs) {
        return Err(format!("{} is not the dump golden/SHA256SUMS names", file.display()));
    }
    let theirs = String::from_utf8(theirs).expect("a dump is UTF-8");
    if ours != theirs {
        return Err(format!("{name} differs from the Java loaders' image at {}", first_difference(ours, &theirs)));
    }
    Ok(())
}

#[test]
fn every_realm_has_its_hash() {
    for [name, _, _] in REALMS {
        committed(name);
    }
}

fn realm(index: usize) {
    let [name, root, conf] = REALMS[index];
    let (Some(data_root), Some(upstream), Some(golden)) =
        (common::data_root(), common::upstream_server(), common::world_golden())
    else {
        return;
    };
    let dir: &Path = if root == "root" { &data_root } else { &upstream };
    let ours = dump(name, dir, conf).unwrap_or_else(|e| panic!("{name} does not boot: {e}"));
    if let Err(e) = compare(name, &ours, &golden) {
        panic!("{e}");
    }
}

#[test]
fn root_uranium() {
    realm(0);
}

#[test]
fn root_rsccabbage() {
    realm(1);
}

#[test]
fn root_rsccoleslaw() {
    realm(2);
}

#[test]
fn root_default() {
    realm(3);
}

#[test]
fn root_authentic_live() {
    realm(4);
}

#[test]
fn upstream_preservation() {
    realm(5);
}

#[test]
fn upstream_openpk() {
    realm(6);
}

#[test]
fn upstream_2001scape() {
    realm(7);
}

const DAMAGE: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../world/src/test/resources/fastrsc/world/golden/damage.tsv"
));

/// A case of `damage.tsv`: its name, which directory it copies, the conf it boots and its edits, each a line's
/// fields.
struct Case {
    name: String,
    source: &'static str,
    conf: &'static str,
    edits: Vec<Vec<&'static str>>,
}

fn cases() -> Vec<Case> {
    let mut out: Vec<Case> = Vec::new();
    for line in DAMAGE.split('\n') {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let f: Vec<&str> = line.split('\t').collect();
        if f[0] == "case" {
            out.push(Case { name: format!("damaged-{}", f[1]), source: f[2], conf: f[3], edits: Vec::new() });
        } else {
            out.last_mut().expect("a case before its edits").edits.push(f);
        }
    }
    out
}

/// A text field: `\n` a line feed, `\r` a carriage return, `\t` a tab, `\\` a backslash.
fn text(field: &str) -> Vec<u8> {
    let mut out = String::new();
    let mut chars = field.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        out.push(match chars.next() {
            Some('n') => '\n',
            Some('r') => '\r',
            Some('t') => '\t',
            Some('\\') => '\\',
            other => panic!("damage.tsv: no escape {other:?}"),
        });
    }
    out.into_bytes()
}

/// `bytes` with the `n`-th `from`, counted from 1, replaced by `to`.
fn replaced(file: &str, bytes: &[u8], n: usize, from: &[u8], to: &[u8]) -> Vec<u8> {
    let mut found = 0;
    for i in 0..=bytes.len().saturating_sub(from.len()) {
        if bytes[i..].starts_with(from) {
            found += 1;
            if found == n {
                return [&bytes[..i], to, &bytes[i + from.len()..]].concat();
            }
        }
    }
    panic!("damage.tsv: {file} has {found} of {}", String::from_utf8_lossy(from));
}

/// `bytes` as a gzip file of one member, its deflate stream of stored blocks.
fn gzipped(bytes: &[u8]) -> Vec<u8> {
    let mut crc = 0xffff_ffffu32;
    for &b in bytes {
        crc ^= b as u32;
        for _ in 0..8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xedb8_8320 } else { crc >> 1 };
        }
    }
    let mut out = vec![0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 0xff];
    let mut blocks = bytes.chunks(0xffff).peekable();
    if blocks.peek().is_none() {
        out.extend_from_slice(&[1, 0, 0, 0xff, 0xff]);
    }
    while let Some(block) = blocks.next() {
        out.push(blocks.peek().is_none() as u8);
        out.extend_from_slice(&(block.len() as u16).to_le_bytes());
        out.extend_from_slice(&(!(block.len() as u16)).to_le_bytes());
        out.extend_from_slice(block);
    }
    out.extend_from_slice(&(!crc).to_le_bytes());
    out.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
    out
}

fn copy_tree(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("a directory made");
    for entry in std::fs::read_dir(from).unwrap_or_else(|e| panic!("{}: {e}", from.display())) {
        let entry = entry.expect("a directory entry");
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy_tree(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), &target).expect("a file copied");
        }
    }
}

impl Case {
    /// Copies `from`'s confs, text files, definitions and data into `to`, then makes the edits there.
    fn apply(&self, from: &Path, to: &Path) {
        std::fs::create_dir_all(to).expect("a directory made");
        for entry in std::fs::read_dir(from).unwrap_or_else(|e| panic!("{}: {e}", from.display())) {
            let entry = entry.expect("a directory entry");
            let name = entry.file_name().into_string().expect("a file named in UTF-8");
            if entry.path().is_file() && (name.ends_with(".conf") || name.ends_with(".txt")) {
                std::fs::copy(entry.path(), to.join(&name)).expect("a file copied");
            }
        }
        for sub in ["conf/server/defs", "conf/server/data"] {
            copy_tree(&from.join(sub), &to.join(sub));
        }
        for e in &self.edits {
            let file = to.join(e[1]);
            let read = || std::fs::read(&file).unwrap_or_else(|err| panic!("{}: {err}", file.display()));
            let field = |i: usize| e.get(i).copied().unwrap_or("");
            match e[0] {
                "cut" => {
                    let mut bytes = read();
                    bytes.resize(field(2).parse().expect("a length"), 0);
                    std::fs::write(&file, bytes).expect("a file written");
                }
                "replace" => {
                    let n = field(2).parse().expect("a count");
                    std::fs::write(&file, replaced(e[1], &read(), n, &text(field(3)), &text(field(4))))
                        .expect("a file written");
                }
                "write" => std::fs::write(&file, text(field(2))).expect("a file written"),
                "delete" => std::fs::remove_file(&file).expect("a file deleted"),
                "copy" => {
                    std::fs::copy(&file, to.join(field(2))).expect("a file copied");
                }
                "zero" => {
                    let mut bytes = read();
                    let offset: i64 = field(2).parse().expect("an offset");
                    let from = if offset < 0 { bytes.len() - offset.unsigned_abs() as usize } else { offset as usize };
                    let count: usize = field(3).parse().expect("a length");
                    bytes[from..from + count].fill(0);
                    std::fs::write(&file, bytes).expect("a file written");
                }
                "gzip" => {
                    std::fs::write(to.join(format!("{}.gz", e[1])), gzipped(&read())).expect("a file written");
                    std::fs::remove_file(&file).expect("a file deleted");
                }
                other => panic!("damage.tsv: no edit {other}"),
            }
        }
    }
}

/// A directory for one case's copy, removed when it is done with.
struct Copy(PathBuf);

impl Copy {
    fn new(name: &str) -> Copy {
        let dir = std::env::temp_dir().join(format!("fastrsc-world-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        Copy(dir)
    }
}

impl Drop for Copy {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn every_case_has_its_hash() {
    let cases = cases();
    assert!(cases.len() >= 50, "{} cases", cases.len());
    assert_eq!(REALMS.len() + cases.len(), SUMS.lines().count());
    for c in cases {
        committed(&c.name);
    }
}

#[test]
fn damaged_data_roots() {
    let (Some(data_root), Some(upstream), Some(golden)) =
        (common::data_root(), common::upstream_server(), common::world_golden())
    else {
        return;
    };
    let cases = cases();
    let next = AtomicUsize::new(0);
    let failures: Mutex<Vec<String>> = Mutex::new(Vec::new());
    let workers = std::thread::available_parallelism().map_or(1, |n| n.get()).min(4);
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                while let Some(c) = cases.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let copy = Copy::new(&c.name);
                    c.apply(if c.source == "root" { &data_root } else { &upstream }, &copy.0);
                    let ours = dump_or_error(&c.name, &copy.0, c.conf);
                    if let Err(e) = compare(&c.name, &ours, &golden) {
                        failures.lock().expect("the failures").push(e);
                    }
                }
            });
        }
    });
    let mut failures = failures.into_inner().expect("the failures");
    failures.sort();
    assert!(failures.is_empty(), "{} of {} cases differ:\n{}", failures.len(), cases.len(), failures.join("\n"));
}
