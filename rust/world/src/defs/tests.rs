#![cfg(test)]

use super::definition_loader::interp;
use super::defs_xml;
use super::records::{SceneryDef, TileDef};
use crate::testing::TempDir;
use crate::xml::Element;

fn xml(dir: &TempDir, text: &str) -> Element {
    dir.write("d.xml", text);
    defs_xml::root(dir.path(), "d.xml").expect("a document")
}

#[test]
fn fields_the_xml_leaves_out_are_zero_not_their_initialisers() {
    let dir = TempDir::new();
    let root = xml(
        &dir,
        "<GameObjectDef-array><GameObjectDef><name>Tree</name>\
         <description></description><!-- c --><width>0x2</width></GameObjectDef></GameObjectDef-array>",
    );
    let defs: Vec<SceneryDef> = defs_xml::array(&root).expect("definitions");
    let d = &defs[0];
    assert_eq!(Some("Tree"), d.name.as_deref());
    assert_eq!(Some(""), d.description.as_deref());
    assert_eq!(None, d.command1);
    assert_eq!(2, d.width, "XStream decodes ints with Long.decode");
    assert_eq!(0, d.height);
}

#[test]
fn an_unknown_field_fails_the_load() {
    let dir = TempDir::new();
    let root = xml(&dir, "<TileDef-array><TileDef><color>1</color></TileDef></TileDef-array>");
    let e = defs_xml::array::<TileDef>(&root).unwrap_err();
    assert_eq!("java.lang.IllegalArgumentException", e.exception);
}

#[test]
fn ints_wrap_up_to_32_bits() {
    assert_eq!(Ok(-1), defs_xml::parse_int("0xFFFFFFFF"));
    assert_eq!(Ok(-1), defs_xml::parse_int("4294967295"));
    assert_eq!("java.lang.NumberFormatException", defs_xml::parse_int("4294967296").unwrap_err().exception);
    assert_eq!("java.lang.NumberFormatException", defs_xml::parse_int(" 1").unwrap_err().exception);
    assert_eq!(Ok(-1), defs_xml::parse_short("65535"));
}

#[test]
fn a_repeated_map_key_keeps_its_last_value() {
    let dir = TempDir::new();
    let root = xml(&dir, "<map><entry><int>5</int><int>1</int></entry><entry><int>5</int><int>2</int></entry></map>");
    let m = defs_xml::map(&root, defs_xml::int_value, defs_xml::int_value).expect("a map");
    assert_eq!(vec![(&5, &2)], m.iter().collect::<Vec<_>>());
}

#[test]
fn interpolation_is_upstreams() {
    let expected = (((16.0f64 * 98.0 / 98.0).floor() + (96.0f64 * 0.0 / 98.0).floor() + 1.0) as i32 as f64 / 256.0)
        .clamp(0.0, 1.0);
    assert_eq!(expected, interp(16.0, 96.0, 1));
    assert_eq!(1.0, interp(1000.0, 1000.0, 50), "clamped to 1");
}
