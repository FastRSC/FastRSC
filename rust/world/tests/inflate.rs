//! The inflater and the zip reader against `java.util.zip`: `vectors/inflate.txt` is what the Java module's
//! `InflateVectors` writes, deflate streams and what the JDK reads from each, whole, cut short and with a byte
//! changed, on its own and as an entry of a zip archive.

use std::collections::BTreeMap;

use fastrsc_world::io::zip::ZipFile;
use fastrsc_world::io::{gzip, inflate_all};

const VECTORS: &str = include_str!("vectors/inflate.txt");

/// FNV-1a, 64 bits, in hex.
fn fnv(bytes: &[u8]) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{h:016x}")
}

fn unhex(hex: &str) -> Vec<u8> {
    (0..hex.len()).step_by(2).map(|i| u8::from_str_radix(&hex[i..i + 2], 16).expect("two hex digits")).collect()
}

/// A zip archive of one deflated entry, `e`, whose data is `data` and whose headers say it has `csize` bytes of it.
fn archive(data: &[u8], csize: usize) -> Vec<u8> {
    let mut out = Vec::new();
    let sizes = |out: &mut Vec<u8>| {
        out.extend_from_slice(&gzip::crc32(data).to_le_bytes());
        out.extend_from_slice(&(csize as u32).to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    };
    out.extend_from_slice(&[0x50, 0x4b, 3, 4, 10, 0, 0, 0, 8, 0, 0, 0, 0, 0]);
    sizes(&mut out);
    out.extend_from_slice(&[1, 0, 0, 0, b'e']);
    out.extend_from_slice(data);
    let cen = out.len();
    out.extend_from_slice(&[0x50, 0x4b, 1, 2, 10, 0, 10, 0, 0, 0, 8, 0, 0, 0, 0, 0]);
    sizes(&mut out);
    out.extend_from_slice(&[1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, b'e']);
    let end = out.len();
    out.extend_from_slice(&[0x50, 0x4b, 5, 6, 0, 0, 0, 0, 1, 0, 1, 0]);
    out.extend_from_slice(&((end - cen) as u32).to_le_bytes());
    out.extend_from_slice(&(cen as u32).to_le_bytes());
    out.extend_from_slice(&[0, 0]);
    out
}

#[test]
fn reads_what_java_util_zip_reads() {
    let mut streams: BTreeMap<&str, Vec<u8>> = BTreeMap::new();
    let mut reads = 0;
    let mut zips = 0;
    for line in VECTORS.lines() {
        let f: Vec<&str> = line.splitn(if line.starts_with("zip ") { 5 } else { 4 }, ' ').collect();
        if f[0] == "stream" {
            streams.insert(f[1], unhex(f.get(2).copied().unwrap_or("")));
            continue;
        }
        let stream = &streams[f[1]];
        let mut data = stream.clone();
        let mut csize = data.len();
        let edit: Vec<&str> = f[2].split(':').collect();
        match edit[0] {
            "whole" => {}
            "cut" => csize = edit[1].parse().expect("a length"),
            "xor" => data[edit[1].parse::<usize>().expect("an offset")] ^= edit[2].parse::<u8>().expect("a mask"),
            other => panic!("no edit {other}"),
        }
        if f[0] == "read" {
            let ours = match inflate_all(&data[..csize]) {
                Ok(out) => format!("ok {}", fnv(&out)),
                Err(None) => "eof".to_string(),
                Err(Some(message)) => format!("error {message}"),
            };
            assert_eq!(f[3], ours, "{line}");
            reads += 1;
        } else {
            let wanted: usize = f[3].parse().expect("a count");
            let zip = ZipFile::open(archive(&data, csize)).expect("an archive");
            let ours = match zip.read("e", wanted) {
                Ok(got) => {
                    let got = got.expect("the entry");
                    format!("ok {} {}", got.len(), fnv(&got))
                }
                Err(e) if e.exception == "java.io.EOFException" => {
                    format!("eof {}", e.message.as_deref().unwrap_or("null"))
                }
                Err(e) => format!("error {}", e.message.as_deref().unwrap_or("null")),
            };
            assert_eq!(f[4], ours, "{line}");
            zips += 1;
        }
    }
    assert!(reads > 1000 && zips > 2000, "{reads} reads, {zips} zips");
}
