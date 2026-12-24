#![cfg(test)]

use fastrsc_java::string;

use super::jag_archive::JagArchive;
use super::landscape::Landscape;
use super::tile_store::{FULL_BLOCK, TileStore};
use super::world_area;
use crate::testing::TempDir;

fn hash(name: &str) -> i32 {
    let mut h = 0i32;
    for c in string::to_upper_case(name).encode_utf16() {
        h = h.wrapping_mul(61).wrapping_add(c as i32 - 32);
    }
    h
}

/// `"sector bytes"` as commons-compress 1.18's `BZip2CompressorOutputStream` writes it at block size 1, without
/// its four-byte `BZh1` header, as Jagex archives hold a stream.
const HEADERLESS: [u8; 46] = [
    0x31, 0x41, 0x59, 0x26, 0x53, 0x59, 0x70, 0xf6, 0xa3, 0x76, 0x00, 0x00, 0x03, 0x91, 0x80, 0x40, 0x00, 0x1a, 0x00,
    0x9c, 0x20, 0x20, 0x00, 0x22, 0x01, 0xa6, 0xd4, 0x20, 0xc9, 0x88, 0x55, 0xbc, 0xe1, 0xde, 0x01, 0xe2, 0xee, 0x48,
    0xa7, 0x0a, 0x12, 0x0e, 0x1e, 0xd4, 0x6e, 0xc0,
];
const RAW: &[u8] = b"sector bytes";

/// An archive of entries, each stored as given, behind a header saying the archive is stored.
fn archive(dir: &TempDir, names: &[&str], stored: &[&[u8]], uncompressed: &[usize]) -> std::path::PathBuf {
    let mut body = vec![(names.len() >> 8) as u8, names.len() as u8];
    for i in 0..names.len() {
        body.extend_from_slice(&hash(names[i]).to_be_bytes());
        let u = uncompressed[i];
        let c = stored[i].len();
        body.extend_from_slice(&[(u >> 16) as u8, (u >> 8) as u8, u as u8, (c >> 16) as u8, (c >> 8) as u8, c as u8]);
    }
    for s in stored {
        body.extend_from_slice(s);
    }
    let n = body.len();
    let mut file = vec![(n >> 16) as u8, (n >> 8) as u8, n as u8, (n >> 16) as u8, (n >> 8) as u8, n as u8];
    file.extend_from_slice(&body);
    dir.write("a.jag", file)
}

#[test]
fn stored_entries_read_back() {
    let dir = TempDir::new();
    let p = archive(&dir, &["m1.jm", "m2.jm"], &[&[1, 2, 3], &[4, 5]], &[3, 2]);
    let mut a = JagArchive::open(&p, true).expect("an archive read").expect("an archive");
    assert_eq!(Ok(4), a.unpack("M2.JM").expect("unpacked").expect("an entry").read_unsigned_byte());
    assert_eq!(Ok(1), a.unpack("m1.jm").expect("unpacked").expect("an entry").read_byte());
    assert!(a.unpack("m3.jm").expect("unpacked").is_none());
}

#[test]
fn old_mode_decompresses_each_entry() {
    let dir = TempDir::new();
    let p = archive(&dir, &["m0.dat"], &[&HEADERLESS], &[RAW.len()]);
    let mut r = JagArchive::open(&p, false)
        .expect("an archive read")
        .expect("an archive")
        .unpack("m0.dat")
        .expect("unpacked")
        .expect("an entry");
    let got: Vec<u8> = (0..RAW.len()).map(|_| r.read_byte().expect("a byte") as u8).collect();
    assert_eq!(RAW, got);
}

#[test]
fn bzip2_mode_loses_a_compressed_entry_and_the_first_entrys_name() {
    let dir = TempDir::new();
    let p = archive(&dir, &["first", "packed"], &[&[9], &HEADERLESS], &[1, RAW.len()]);
    let mut a = JagArchive::open(&p, true).expect("an archive read").expect("an archive");
    assert!(a.unpack("first").expect("unpacked").is_some());
    assert!(
        a.unpack("packed").expect("unpacked").is_none(),
        "decompression starts at byte 2 of the archive, not at the entry"
    );
    assert!(
        a.unpack("first").expect("unpacked").is_none(),
        "and the BZh1 written over bytes 2-5 replaced the first entry's hash"
    );
}

/// A tile's mask; the cell first, since asking for it can grow the arrays.
fn mask(t: &mut TileStore, x: i32, y: i32) -> i8 {
    let c = t.cell(x, y);
    t.mask[c as usize]
}

#[test]
fn a_new_region_is_fully_blocked() {
    let mut t = TileStore::new();
    assert_eq!(FULL_BLOCK, mask(&mut t, 100, 100));
    assert_eq!(-1, t.cell(-1, 0));
    assert_eq!(-1, t.cell(world_area::WIDTH, 0));
}

#[test]
fn a_write_to_a_shared_region_changes_every_tile_in_it() {
    let mut t = TileStore::new();
    let r = t.region(48, 48);
    t.check_region_values(r);
    assert!(t.collapsed[r as usize]);
    let c = t.cell(50, 60) as usize;
    t.or_mask(c, 0x01);
    for x in 48..96 {
        for y in 48..96 {
            assert_eq!(FULL_BLOCK | 0x01, mask(&mut t, x, y), "{x},{y}");
        }
    }
    // The region next door is its own.
    assert_eq!(FULL_BLOCK, mask(&mut t, 47, 60));
    let l = Landscape::freeze(&t);
    assert!(l.shared(r));
    assert_eq!((FULL_BLOCK | 0x01) as i32, l.traversal_mask(95, 95));
    assert_eq!(FULL_BLOCK as i32, l.traversal_mask(47, 60));
}

#[test]
fn a_region_with_one_different_tile_does_not_collapse() {
    let mut t = TileStore::new();
    let r = t.region(0, 0);
    let corner = t.cell(47, 47) as usize;
    t.elevation[corner] = 1;
    t.check_region_values(r);
    assert!(!t.collapsed[r as usize]);
    let c = t.cell(1, 1) as usize;
    t.or_mask(c, 0x02);
    assert_eq!(FULL_BLOCK, mask(&mut t, 2, 2));
}

#[test]
fn sharing_crosses_planes() {
    // Region row 19 holds rows 912..959: the end of plane 0 and the start of plane 1.
    let mut t = TileStore::new();
    let r = t.region(0, 920);
    t.check_region_values(r);
    let c = t.cell(0, 920) as usize;
    t.or_mask(c, 0x04);
    assert_eq!(FULL_BLOCK | 0x04, mask(&mut t, 0, 950));
    assert_eq!(1, 950 / world_area::PLANE_HEIGHT);
}

#[test]
fn never_made_regions_read_as_new_ones() {
    let l = Landscape::freeze(&TileStore::new());
    assert!(!l.exists(0));
    assert_eq!(None, l.cell(10, 10));
    assert_eq!(FULL_BLOCK as i32, l.traversal_mask(10, 10));
    assert!(!l.projectile_allowed(10, 10));
}

#[test]
fn packed_coordinates() {
    let p = world_area::pack(1007, 4031);
    assert_eq!(1007, world_area::x(p));
    assert_eq!(4031, world_area::y(p));
    assert_eq!(20 * world_area::REGIONS_Y + 83, world_area::region(1007, 4031));
}
