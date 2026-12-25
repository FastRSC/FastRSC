//! A bundle's bytes as the viewer's bundle worker reads them: the gzip, the head, the index of entries and the cells in
//! the index's order, and the bands of sector rows a plane is cut into.

use fastrsc_world3d_bake::mesh_bundles::{self, Entry};

fn gunzip(gz: &[u8]) -> Vec<u8> {
    fastrsc_world::io::gzip::read(gz).expect("a gzip")
}

fn cell(size: usize, fill: u8) -> Vec<u8> {
    vec![fill; size]
}

fn hex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).expect("hex")).collect()
}

#[test]
fn a_bundle_is_its_head_then_its_index_then_its_cells_in_rows_of_b_then_a_then_kind() {
    let parts = mesh_bundles::pack(&[
        Entry { a: 50, b: 51, kind: 0, bytes: vec![1, 2, 3] },
        Entry { a: 49, b: 51, kind: 2, bytes: vec![4] },
        Entry { a: 49, b: 51, kind: 0, bytes: vec![] },
        Entry { a: 52, b: 50, kind: 7, bytes: vec![5, 6] },
    ]);
    assert_eq!(1, parts.len());
    let p = &parts[0];
    let want = hex(&[
        "52534342", // magic, "RSCB"
        "0001",     // bundle format 1
        "0004",     // four entries
        "343207", "00000002", // a 52, b 50, kind 7: 2 bytes
        "313300", "00000000", // a 49, b 51, kind 0: none
        "313302", "00000001", // a 49, b 51, kind 2: 1 byte
        "323300", "00000003", // a 50, b 51, kind 0: 3 bytes
        "0506", "04", "010203",
    ]
    .concat());
    let got = gunzip(&p.gzipped);
    assert_eq!(want, got);
    assert_eq!(want.len() as i32, p.raw_bytes, "its size unpacked, which the viewer sizes its buffer by");
    assert_eq!(50, p.b_min);
    assert_eq!(51, p.b_max);
    assert_eq!(4, p.entries);
    // The worker tells a gzipped bundle from one a server already unzipped by these two bytes.
    assert_eq!(0x1f, p.gzipped[0]);
    assert_eq!(0x8b, p.gzipped[1]);
}

#[test]
fn a_plane_is_cut_into_bands_of_whole_sector_rows_of_at_most_the_part_size() {
    let half = mesh_bundles::PART_RAW_BYTES / 2;
    // Rows 10 and 11 fit one part together; row 12 does not fit beside them; row 13 alone is over the size.
    let entries = vec![
        Entry { a: 1, b: 10, kind: 0, bytes: cell(half - 64, 1) },
        Entry { a: 1, b: 11, kind: 0, bytes: cell(half - 64, 2) },
        Entry { a: 1, b: 12, kind: 0, bytes: cell(64, 3) },
        Entry { a: 2, b: 12, kind: 1, bytes: cell(half, 4) },
        Entry { a: 1, b: 13, kind: 0, bytes: cell(mesh_bundles::PART_RAW_BYTES, 5) },
        Entry { a: 2, b: 13, kind: 0, bytes: cell(1, 6) },
    ];
    let parts = mesh_bundles::pack(&entries);
    assert_eq!(3, parts.len());
    let rows = [[10, 11, 2], [12, 12, 2], [13, 13, 2]];
    for (i, p) in parts.iter().enumerate() {
        assert_eq!(rows[i][0], p.b_min, "part {i}");
        assert_eq!(rows[i][1], p.b_max, "part {i}");
        assert_eq!(rows[i][2], p.entries, "part {i}");
        assert_eq!(p.raw_bytes as usize, gunzip(&p.gzipped).len(), "part {i}");
    }
}
