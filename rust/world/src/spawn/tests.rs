//! Jagex's floor restriction per NPC type (U246): the 2001 config's move_restrict for its types, the recordings'
//! verdict for later ones, none for the rest.

#![cfg(test)]

use super::move_restrict::MoveRestrict;

const COW: i32 = 6;
const MAN: i32 = 11;
const BANKER: i32 = 95;
const FAIRY_BANKER: i32 = 224;
const NOTERAZZO: i32 = 233;
const GNOME_LOCAL: i32 = 592;
const MOURNER: i32 = 502;

#[test]
fn the_table_gives_each_type_its_restriction() {
    assert_eq!(MoveRestrict::OUTDOORS, MoveRestrict::of(COW));
    assert_eq!(MoveRestrict::INDOORS, MoveRestrict::of(BANKER));
    assert_eq!(MoveRestrict::INDOORS, MoveRestrict::of(FAIRY_BANKER));
    assert_eq!(MoveRestrict::INDOORS, MoveRestrict::of(NOTERAZZO));
    assert_eq!(MoveRestrict::OUTDOORS, MoveRestrict::of(GNOME_LOCAL));
    assert_eq!(MoveRestrict::INDOORS, MoveRestrict::of(MOURNER));
    assert_eq!(MoveRestrict::NONE, MoveRestrict::of(MAN));
}

#[test]
fn outdoors_only_forbids_indoor_floor_and_indoors_only_the_rest() {
    assert!(MoveRestrict::forbids(MoveRestrict::OUTDOORS, true));
    assert!(!MoveRestrict::forbids(MoveRestrict::OUTDOORS, false));
    assert!(MoveRestrict::forbids(MoveRestrict::INDOORS, false));
    assert!(!MoveRestrict::forbids(MoveRestrict::INDOORS, true));
    assert!(!MoveRestrict::forbids(MoveRestrict::NONE, true));
    assert!(!MoveRestrict::forbids(MoveRestrict::NONE, false));
}
