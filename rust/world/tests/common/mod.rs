//! What the integration tests read from outside the checkout, and SHA-256 for the files they hold hashes of.

#![allow(dead_code)]

use std::path::PathBuf;

/// The maintainers' default path of `key`, relative to the home directory, shared with the Gradle build's tests
/// (`ops/test-inputs.properties`): none in a checkout without the file, which a published snapshot is.
fn default_of(key: &str) -> Option<String> {
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/../../ops/test-inputs.properties");
    let defaults = std::fs::read_to_string(file).ok()?;
    defaults.lines().find_map(|l| l.strip_prefix(key).and_then(|rest| rest.strip_prefix('='))).map(str::to_owned)
}

/// Whether a missing input skips its test: `FASTRSC_PUBLIC=true`, for a checkout without the maintainers' data.
pub fn public_mode() -> bool {
    std::env::var("FASTRSC_PUBLIC").is_ok_and(|v| v == "true")
}

fn home() -> PathBuf {
    PathBuf::from(std::env::var("HOME").expect("HOME"))
}

/// The directory the environment variable `variable` names, else the default of `key` in the Gradle build's test
/// inputs; `None` with neither.
fn named(variable: &str, key: &str) -> Option<PathBuf> {
    if let Ok(path) = std::env::var(variable) {
        return Some(PathBuf::from(path));
    }
    default_of(key).map(|path| home().join(path))
}

/// An input directory, or `None` when it is missing in the public mode. Missing otherwise fails the test.
fn dir(variable: &str, key: &str) -> Option<PathBuf> {
    let path = named(variable, key);
    if let Some(path) = &path
        && path.is_dir()
    {
        return Some(path.clone());
    }
    let at = path.map_or("no path".to_owned(), |p| p.display().to_string());
    if public_mode() {
        eprintln!("skipped: no {key} at {at} ({variable} names another)");
        return None;
    }
    panic!("no {key} at {at}: {variable} names another, FASTRSC_PUBLIC=true skips the tests that read it");
}

/// The test data root: `FASTRSC_DATA_ROOT`, else the Gradle build's `fastrsc.dataRoot`.
pub fn data_root() -> Option<PathBuf> {
    dir("FASTRSC_DATA_ROOT", "fastrsc.dataRoot")
}

/// Upstream's server directory: `FASTRSC_UPSTREAM_SERVER`, else the Gradle build's `world.upstreamServer`.
pub fn upstream_server() -> Option<PathBuf> {
    dir("FASTRSC_UPSTREAM_SERVER", "world.upstreamServer")
}

/// The Java loaders' dumps: `FASTRSC_WORLD_GOLDEN`, else where `:world:dumpImage` writes them in this checkout.
pub fn world_golden() -> Option<PathBuf> {
    let variable = "FASTRSC_WORLD_GOLDEN";
    let path = std::env::var(variable).map_or_else(
        |_| PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../world/build/world-golden")),
        PathBuf::from,
    );
    if path.is_dir() {
        return Some(path);
    }
    if public_mode() {
        eprintln!("skipped: no image dumps at {} ({variable} names another)", path.display());
        return None;
    }
    panic!(
        "no image dumps at {}: :world:dumpImage writes them, {variable} names another, FASTRSC_PUBLIC=true skips the \
         tests that read them",
        path.display()
    );
}

const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5, 0xd807aa98,
    0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786,
    0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8,
    0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13,
    0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819,
    0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a,
    0x5b9cca4f, 0x682e6ff3, 0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
    0xc67178f2,
];

/// SHA-256, in hex.
pub fn sha256(data: &[u8]) -> String {
    let mut h: [u32; 8] =
        [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19];
    let mut message = data.to_vec();
    message.push(0x80);
    while message.len() % 64 != 56 {
        message.push(0);
    }
    message.extend_from_slice(&(data.len() as u64 * 8).to_be_bytes());
    for block in message.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for (i, word) in block.as_chunks::<4>().0.iter().enumerate() {
            w[i] = u32::from_be_bytes(*word);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let mut v = h;
        for i in 0..64 {
            let s1 = v[4].rotate_right(6) ^ v[4].rotate_right(11) ^ v[4].rotate_right(25);
            let ch = (v[4] & v[5]) ^ (!v[4] & v[6]);
            let t1 = v[7].wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = v[0].rotate_right(2) ^ v[0].rotate_right(13) ^ v[0].rotate_right(22);
            let maj = (v[0] & v[1]) ^ (v[0] & v[2]) ^ (v[1] & v[2]);
            let t2 = s0.wrapping_add(maj);
            v = [t1.wrapping_add(t2), v[0], v[1], v[2], v[3].wrapping_add(t1), v[4], v[5], v[6]];
        }
        for (state, add) in h.iter_mut().zip(v) {
            *state = state.wrapping_add(add);
        }
    }
    h.iter().map(|word| format!("{word:08x}")).collect()
}

#[test]
fn sha256_of_the_standard_vectors() {
    assert_eq!("e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855", sha256(b""));
    assert_eq!("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad", sha256(b"abc"));
    assert_eq!(
        "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1",
        sha256(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq")
    );
}

/// The corpora's reference jar, the embedded jar of the commit they were recorded on: `FASTRSC_REFERENCE_JAR`, else
/// the Gradle build's `server.referenceJar`.
pub fn reference_jar() -> Option<PathBuf> {
    let (variable, key) = ("FASTRSC_REFERENCE_JAR", "server.referenceJar");
    let path = named(variable, key);
    if let Some(path) = &path
        && path.is_file()
    {
        return Some(path.clone());
    }
    let at = path.map_or("no path".to_owned(), |p| p.display().to_string());
    if public_mode() {
        eprintln!("skipped: no {key} at {at} ({variable} names another)");
        return None;
    }
    panic!("no {key} at {at}: {variable} names another, FASTRSC_PUBLIC=true skips the tests that read it");
}
