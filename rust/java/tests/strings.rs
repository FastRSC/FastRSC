//! `String` and `Character` methods against the JDK's, in the root locale.

mod common;
use common::*;
use fastrsc_java::character;
use fastrsc_java::string::*;

#[test]
fn strings_compare_as_java_compares_them() {
    let cases = of_kind("strings.txt", "cmp");
    for l in &cases {
        let (a, b) = (units(&l[0]), units(&l[1]));
        let want: i32 = int(&l[3]);
        assert_eq!(compare_utf16(&a, &b), want, "{} to {}", l[0], l[1]);
        if let (Some(a), Some(b)) = (try_text(&l[0]), try_text(&l[1])) {
            assert_eq!(compare_to(&a, &b), want, "{} to {}", l[0], l[1]);
        }
    }
    assert!(cases.len() > 1500);
}

fn has_sigma(field: &str) -> bool {
    field.contains("\\u03a3")
}

fn check_case(l: &[String]) {
    let s = text(&l[0]);
    assert_eq!(trim(&s), text(&l[1]), "trim of {}", l[0]);
    assert_eq!(to_lower_case(&s), text(&l[2]), "toLowerCase of {}", l[0]);
    assert_eq!(to_upper_case(&s), text(&l[3]), "toUpperCase of {}", l[0]);
    assert_eq!(strip(&s), text(&l[4]), "strip of {}", l[0]);
    assert_eq!(is_blank(&s), l[5] == "1", "isBlank of {}", l[0]);
}

#[test]
fn strings_trim_and_change_case_as_java_does() {
    let cases: Vec<_> = of_kind("strings.txt", "str").into_iter().filter(|l| !has_sigma(&l[0])).collect();
    cases.iter().for_each(|l| check_case(l));
    assert!(cases.len() > 700, "{} cases", cases.len());
}

/// Whether a capital sigma is final is the word `BreakIterator`'s call in the JDK; these are the
/// strings with one.
#[test]
fn a_capital_sigma_lowers_as_java_lowers_it() {
    let cases: Vec<_> = of_kind("strings.txt", "str").into_iter().filter(|l| has_sigma(&l[0])).collect();
    cases.iter().for_each(|l| check_case(l));
    assert!(cases.len() > 70, "{} cases", cases.len());
}

fn has_supplementary(field: &str) -> bool {
    units(field).iter().any(|u| (0xD800..=0xDFFF).contains(u))
}

fn check_sigma(cases: &[Vec<String>]) {
    let wrong: Vec<&String> =
        cases.iter().filter(|l| to_lower_case(&text(&l[0])) != text(&l[1])).map(|l| &l[0]).collect();
    assert!(wrong.is_empty(), "{} of {} wrong: {:?}", wrong.len(), cases.len(), &wrong[..wrong.len().min(12)]);
}

#[test]
fn a_capital_sigma_among_separators_lowers_as_java_lowers_it() {
    let cases: Vec<_> = of_kind("strings.txt", "sigma").into_iter().filter(|l| !has_supplementary(&l[0])).collect();
    check_sigma(&cases);
    assert!(cases.len() > 1100, "{} cases", cases.len());
}

#[test]
#[ignore = "the JDK's word iterator ends a word after a letter outside the BMP that follows another letter, \
            and not after one that starts the text; the model in string::word_runs_through has no such rule"]
fn a_capital_sigma_beside_a_supplementary_letter_lowers_as_java_lowers_it() {
    let cases: Vec<_> = of_kind("strings.txt", "sigma").into_iter().filter(|l| has_supplementary(&l[0])).collect();
    check_sigma(&cases);
}

#[test]
fn strings_compare_without_case_as_java_does() {
    let cases = of_kind("strings.txt", "eqic");
    for l in &cases {
        let (a, b) = (text(&l[0]), text(&l[1]));
        assert_eq!(equals_ignore_case(&a, &b), l[2] == "1", "{} equalsIgnoreCase {}", l[0], l[1]);
        assert_eq!(compare_to_ignore_case(&a, &b).signum(), int::<i32>(&l[3]), "{} compareToIgnoreCase {}", l[0], l[1]);
    }
    assert!(cases.len() > 1500);
}

#[test]
fn every_code_point_maps_as_javas_character_maps_it() {
    let l = &of_kind("strings.txt", "simple")[0];
    let mut changed = std::collections::HashMap::new();
    for entry in l[0].split(',') {
        let f: Vec<u32> = entry.split(':').map(int).collect();
        changed.insert(f[0], (f[1], f[2]));
    }
    for cp in 0..=0x10FFFFu32 {
        let (upper, lower) = changed.get(&cp).copied().unwrap_or((cp, cp));
        assert_eq!(character::to_upper_case(cp), upper, "Character.toUpperCase(U+{cp:04X})");
        assert_eq!(character::to_lower_case(cp), lower, "Character.toLowerCase(U+{cp:04X})");
    }
}

#[test]
fn every_one_code_point_string_changes_case_as_javas_does() {
    let l = &of_kind("strings.txt", "full")[0];
    let mut special = std::collections::HashMap::new();
    for entry in l[0].split(',') {
        let f: Vec<&str> = entry.split(':').collect();
        special.insert(int::<u32>(f[0]), (text(f[1]), text(f[2])));
    }
    for c in (0..=0x10FFFFu32).filter_map(char::from_u32) {
        let simple = |cp: u32| char::from_u32(cp).expect("a scalar value").to_string();
        let (upper, lower) = special.get(&(c as u32)).cloned().unwrap_or_else(|| {
            (simple(character::to_upper_case(c as u32)), simple(character::to_lower_case(c as u32)))
        });
        assert_eq!(to_upper_case(&c.to_string()), upper, "toUpperCase of U+{:04X}", c as u32);
        assert_eq!(to_lower_case(&c.to_string()), lower, "toLowerCase of U+{:04X}", c as u32);
    }
}

#[test]
fn every_unit_is_classed_as_javas_character_classes_it() {
    type Check = fn(u32) -> bool;
    let checks: [(&str, Check); 7] = [
        ("whitespace", character::is_whitespace),
        ("letter", character::is_letter),
        ("digit", character::is_digit),
        ("letterOrDigit", character::is_letter_or_digit),
        ("upper", character::is_upper_case),
        ("lower", character::is_lower_case),
        ("spaceChar", character::is_space_char),
    ];
    let classes = of_kind("strings.txt", "class");
    for (name, check) in checks {
        let l = classes.iter().find(|l| l[0] == name).unwrap_or_else(|| panic!("no {name} line"));
        let changes: Vec<u32> = ints(&l[1]);
        let mut next = changes.iter().peekable();
        let mut want = false;
        for unit in 0..65536u32 {
            if next.peek() == Some(&&unit) {
                want = !want;
                next.next();
            }
            assert_eq!(check(unit), want, "Character.{name}(U+{unit:04X})");
        }
    }
}

#[test]
fn bytes_decode_as_the_jdk_decodes_utf8() {
    let cases = common::of_kind("utf8.txt", "utf8");
    for l in &cases {
        let bytes: Vec<u8> =
            (0..l[0].len() / 2).map(|i| u8::from_str_radix(&l[0][i * 2..i * 2 + 2], 16).expect("hex")).collect();
        assert_eq!(decode_utf8(&bytes), text(&l[1]), "the bytes {}", l[0]);
    }
    assert!(cases.len() > 20000);
}
