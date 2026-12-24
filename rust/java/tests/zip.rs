//! `zip`'s deflate, CRC-32 and Adler-32 against the JDK's (tests/java/ZipVectors.java): every stream byte for byte.

mod common;
use common::*;
use fastrsc_java::{Lcg, Random, zip};

/// `ZipVectors.input`.
fn input(kind: &str, length: usize, seed: i64) -> Vec<u8> {
    let mut r = Lcg::new(seed);
    let mut b = vec![0u8; length];
    match kind {
        "random" => {
            for x in &mut b {
                *x = r.next_int_bound(256) as u8;
            }
        }
        "text" => {
            let mut words = Vec::new();
            for _ in 0..200 {
                let n = 2 + r.next_int_bound(9) as usize;
                words.push((0..n).map(|_| b'a' + r.next_int_bound(26) as u8).collect::<Vec<u8>>());
            }
            let mut i = 0;
            while i < length {
                let bound = if r.next_int_bound(8) == 0 { words.len() as i32 } else { 20 };
                let w = &words[r.next_int_bound(bound) as usize];
                for &c in w {
                    if i >= length {
                        break;
                    }
                    b[i] = c;
                    i += 1;
                }
                if i < length {
                    b[i] = if r.next_int_bound(10) == 0 { b'\n' } else { b' ' };
                    i += 1;
                }
            }
        }
        "runs" => {
            let mut i = 0;
            while i < length {
                let v = if r.next_int_bound(4) == 0 { r.next_int_bound(256) } else { 0 };
                let bound = if r.next_int_bound(2) == 0 { 8 } else { 600 };
                let n = 1 + r.next_int_bound(bound);
                for _ in 0..n {
                    if i >= length {
                        break;
                    }
                    b[i] = v as u8;
                    i += 1;
                }
            }
        }
        "skewed" => {
            for x in &mut b {
                *x = (r.next_int_bound(6) * r.next_int_bound(6)) as u8;
            }
        }
        "rows" => {
            let colours = [0x00FF00, 0xFFFFFF, 0xFF0000, 0xFFAFAF, 0x00FFFF, 0xFF00FF, 0xFFFF00];
            let (mut i, mut x, mut colour, mut left) = (0, 0, 0i32, 0i32);
            while i < length {
                if x == 0 {
                    b[i] = 0;
                    i += 1;
                } else {
                    let was = left;
                    left -= 1;
                    if was <= 0 {
                        left = r.next_int_bound(12);
                        colour = if r.next_int_bound(3) == 0 { colours[r.next_int_bound(7) as usize] } else { 0 };
                    }
                    for k in (0..3).rev() {
                        if i >= length {
                            break;
                        }
                        b[i] = (colour >> (8 * k)) as u8;
                        i += 1;
                    }
                }
                x = (x + 1) % 246;
            }
        }
        other => panic!("kind {other}"),
    }
    b
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

#[test]
fn deflate_writes_the_jdks_streams() {
    let cases = of_kind("zip.txt", "deflate");
    assert_eq!(cases.len(), 5 * 18 * 6 * 2);
    for c in &cases {
        let (kind, level, length, seed) = (&c[0], c[1].parse().unwrap(), c[2].parse().unwrap(), c[3].parse().unwrap());
        let out = zip::deflate(level, &input(kind, length, seed));
        let at = format!("{kind} level {level}, {length} bytes, seed {seed}");
        if c[6] != "-" {
            assert_eq!(hex(&out), c[6], "{at}");
        }
        assert_eq!(out.len().to_string(), c[4], "{at}: length");
        assert_eq!(format!("{:08x}", zip::crc32(0, &out)), c[5], "{at}: CRC-32");
    }
}

#[test]
fn checksums_are_the_jdks() {
    for c in of_kind("zip.txt", "checksums") {
        let input = input(&c[0], c[1].parse().unwrap(), 3);
        assert_eq!(format!("{:08x}", zip::crc32(0, &input)), c[2], "{} {}", c[0], c[1]);
        assert_eq!(format!("{:08x}", zip::adler32(1, &input)), c[3], "{} {}", c[0], c[1]);
        let (a, b) = input.split_at(input.len() / 3);
        assert_eq!(zip::crc32(zip::crc32(0, a), b), zip::crc32(0, &input));
        assert_eq!(zip::adler32(zip::adler32(1, a), b), zip::adler32(1, &input));
    }
}
