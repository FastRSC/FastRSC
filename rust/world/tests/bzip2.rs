//! The bzip2 decoder against commons-compress 1.18: `vectors/blocks.bz2` and `vectors/bzip2.txt` are what the Java
//! module's `Bzip2Vectors` writes, a stream of several blocks and, for each way of reading it whole or damaged,
//! whether the read ended or threw and a hash of the destination afterwards.

use fastrsc_world::io::bzip2;

const STREAM: &[u8] = include_bytes!("vectors/blocks.bz2");
const VECTORS: &str = include_str!("vectors/bzip2.txt");
const RAW_LENGTH: usize = 260000;

/// FNV-1a, 64 bits, in hex.
fn fnv(bytes: &[u8]) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{h:016x}")
}

fn flipped(at: usize, bits: u8) -> Vec<u8> {
    let mut out = STREAM.to_vec();
    out[at] ^= bits;
    out
}

fn raw() -> Vec<u8> {
    let mut raw = vec![0u8; RAW_LENGTH];
    let mut x: u64 = 88172645463325252;
    for (i, b) in raw.iter_mut().enumerate() {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        *b = if i < 20000 {
            (x >> 40) as u8
        } else if i < 60000 {
            ((i / 300) * 7) as u8
        } else if i < 230000 {
            if x >> 56 == 0 { (x >> 33) as u8 } else { b'a' + (i % 7) as u8 }
        } else if i % 251 < 3 {
            0
        } else {
            (i >> 9) as u8
        };
    }
    raw
}

#[test]
fn reads_what_commons_compress_reads() {
    let mut lines = VECTORS.lines();
    assert_eq!(lines.next(), Some(format!("raw {}", fnv(&raw())).as_str()));
    let mut cases = 0;
    for line in lines {
        let name = line.split(' ').next().expect("a name");
        let (stream, length): (Vec<u8>, usize) = match name {
            "whole" => (STREAM.to_vec(), RAW_LENGTH),
            "longer" => (STREAM.to_vec(), RAW_LENGTH + 10),
            "shorter" => (STREAM.to_vec(), 150000),
            "cut-2000" => (STREAM[..STREAM.len() - 2000].to_vec(), RAW_LENGTH),
            "first-3000" => (STREAM[..3000].to_vec(), RAW_LENGTH),
            "headerless" => (STREAM[4..].to_vec(), RAW_LENGTH),
            "flip-middle" => (flipped(STREAM.len() / 2, 0x10), RAW_LENGTH),
            "flip-end" => (flipped(STREAM.len() - 3, 0x01), RAW_LENGTH),
            "flip-20" => (flipped(20, 0x04), RAW_LENGTH),
            "flip-12" => (flipped(12, 0x80), RAW_LENGTH),
            "flip-level" => (flipped(3, 0x08), RAW_LENGTH),
            "empty" => (Vec::new(), RAW_LENGTH),
            _ => panic!("no case {name}"),
        };
        let mut dest = vec![0x55u8; length];
        let how = if bzip2::read(&stream, &mut dest).is_ok() { "ok" } else { "error" };
        assert_eq!(line, format!("{name} {how} {}", fnv(&dest)));
        cases += 1;
    }
    assert_eq!(12, cases);
}

#[test]
fn the_whole_stream_is_the_bytes_compressed() {
    let mut dest = vec![0u8; RAW_LENGTH];
    assert_eq!(Ok(()), bzip2::read(STREAM, &mut dest));
    assert!(raw() == dest);
}
