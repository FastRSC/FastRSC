//! `fastrsc.server.net.BotNotesTest`, case for case, and `vectors/bot-notes.txt`, the Java `BotNotes`'s answers
//! (`vectors/BotNotesVectors.java`).

#![cfg(feature = "host")]

use fastrsc_server::net::bot_notes::{self, no_names};

/// A status of one line, template 1: the number 12,345, an NPC's def (kind 1, id 4) and a text, `a*"b"*`.
const STATUS: &[u8] = &[
    1, 1, 0, 0, 0, 1, 3, 4, 0x40, 0xc8, 0x1c, 0x80, 0, 0, 0, 0, 6, 1, 0, 0, 0, 4, 5, 0, 6, b'a', b'*', b'"', b'b',
    b'"', b'*',
];

#[test]
fn a_status_reads_as_the_page_reads_it_each_def_named_by_the_world() {
    let names = |kind: i32, id: i32| (kind == 1 && id == 4).then(|| "Goblin".to_string());
    let json = bot_notes::status(STATUS, &names).unwrap();
    assert_eq!(
        "{\"md\":true,\"lines\":[{\"t\":1,\"v\":[12345,{\"def\":\"npc\",\"id\":4,\"name\":\"Goblin\"},\"a*\\\"b\\\"*\"]}]}",
        json
    );
    let read: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!("a*\"b\"*", read["lines"][0]["v"][2].as_str().unwrap(), "JSON that reads");
    let unnamed: serde_json::Value = serde_json::from_str(&bot_notes::status(STATUS, &no_names).unwrap()).unwrap();
    assert_eq!("{\"def\":\"npc\",\"id\":4}", unnamed["lines"][0]["v"][1].to_string(), "a def the world does not name");
    assert_eq!("null", bot_notes::status(&[], &names).unwrap(), "no status");
}

#[test]
fn a_log_entry_reads_with_its_tick_and_a_text_whole() {
    let entry = [0, 0, 1, 0, 1, 0xff, 0xff, 0xff, 0xff, 1, 5, 0, 2, b'h', b'i'];
    assert_eq!("{\"tick\":256,\"md\":true,\"line\":{\"text\":\"hi\"}}", bot_notes::entry(&entry, &no_names).unwrap());
    let half = [0, 0, 0, 1, 0, 0xff, 0xff, 0xff, 0xff, 1, 4, 0x3f, 0xf8, 0, 0, 0, 0, 0, 0];
    assert_eq!("{\"tick\":1,\"md\":false,\"line\":{\"text\":1.5}}", bot_notes::entry(&half, &no_names).unwrap());
}

#[test]
fn bytes_past_a_note_or_an_unknown_value_are_malformed() {
    let mut longer = STATUS.to_vec();
    longer.push(0);
    assert!(bot_notes::status(&longer, &no_names).is_err());
    let unknown = [1, 1, 0, 0, 0, 0, 1, 9];
    assert!(bot_notes::status(&unknown, &no_names).is_err());
}

#[test]
fn a_status_kept_gets_its_templates_parts_and_needs_no_program() {
    let ir = "{\"version\":1,\"body\":[{\"k\":\"x\",\"s\":\"]}\\\"\"}],\"templates\":[[\"a \",\"\"],[\"Killed \\\"\",\" \",\", \",\"!\"]],\"end\":2}";
    let templates = bot_notes::templates(ir);
    assert_eq!("[[\"a \",\"\"],[\"Killed \\\"\",\" \",\", \",\"!\"]]", templates);
    let parts = bot_notes::parts(&templates);
    let want: Vec<Vec<String>> =
        vec![vec!["a ".into(), "".into()], vec!["Killed \"".into(), " ".into(), ", ".into(), "!".into()]];
    assert_eq!(want, parts);
    assert_eq!(
        "{\"md\":true,\"lines\":[{\"parts\":[\"Killed \\\"\",\" \",\", \",\"!\"],\"v\":[12345,{\"def\":\"npc\",\"id\":4},\"a*\\\"b\\\"*\"]}]}",
        bot_notes::status_with(STATUS, &no_names, Some(&parts)).unwrap()
    );
    assert_eq!(
        "{\"md\":true,\"lines\":[{\"parts\":[\"\",\"\",\"\",\"\"],\"v\":[12345,{\"def\":\"npc\",\"id\":4},\"a*\\\"b\\\"*\"]}]}",
        bot_notes::status_with(STATUS, &no_names, Some(&[])).unwrap(),
        "a template not found: its values alone"
    );
    assert_eq!("[]", bot_notes::templates("{\"version\":1}"));
    assert_eq!("[]", bot_notes::templates("not json"));
    assert!(bot_notes::parts("[[1]]").is_empty());
}

/// `BotNotesVectors.NAMES`.
/// A template's lone surrogates, which a bot's script may hold (bot_lang's ir.rs escapes them) and Java's `String` keeps
/// (BotNotes.java:287): in a status kept they reach the store's `last_status` as the driver writes them, each `?`
/// (BotNotes.java:93, HostedDesired.java:327). A text of a surrogate's three bytes is one U+FFFD, as `new String(bytes,
/// UTF_8)` reads it (BotNotes.java:126).
/// The answers are the Java `BotNotes`'s, its strings as UTF-8.
#[test]
fn lone_surrogates_in_templates_and_texts_read_as_javas_strings_are_written() {
    let parts = bot_notes::parts("[[\"a\\ud800\",\"\\udc00b\"],[\"\\ud83d\\ude00\\ud83d\"]]");
    let want: Vec<Vec<String>> = vec![vec!["a?".into(), "?b".into()], vec!["\u{1F600}?".into()]];
    assert_eq!(want, parts, "each lone surrogate a ?, a pair its character");
    let one = [0, 1, 0, 0, 0, 0, 1, 4, 0x3f, 0xf0, 0, 0, 0, 0, 0, 0];
    assert_eq!(
        "{\"md\":false,\"lines\":[{\"parts\":[\"a?\",\"?b\"],\"v\":[1]}]}",
        bot_notes::status_with(&one, &no_names, Some(&parts)).unwrap()
    );
    assert_eq!("[[\"\\ud800\"]]", bot_notes::templates("{\"templates\":[[\"\\ud800\"]]}"), "the escapes as they stand");
    let encoded = [0, 0, 0, 1, 0, 0xff, 0xff, 0xff, 0xff, 1, 5, 0, 4, 0xed, 0xa0, 0x80, b'A'];
    assert_eq!(
        "{\"tick\":1,\"md\":false,\"line\":{\"text\":\"\u{FFFD}A\"}}",
        bot_notes::entry(&encoded, &no_names).unwrap()
    );
}

fn names(kind: i32, id: i32) -> Option<String> {
    if kind == 1 && id % 2 == 0 {
        Some(format!("Gob\"lin\\ {id}\u{2028}\t"))
    } else if kind == 4 && (0..3).contains(&id) {
        Some(format!("Prayer é{id}"))
    } else {
        None
    }
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len() / 2).map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).expect("hex")).collect()
}

fn text(s: &str) -> String {
    String::from_utf8(unhex(s)).expect("UTF-8")
}

fn answer(r: Result<String, fastrsc_server::net::engine_frames::Malformed>) -> String {
    match r {
        Ok(s) => format!("= {s}"),
        Err(e) => format!("! {}", e.0),
    }
}

#[test]
fn the_notes_read_as_javas_vectors() {
    let lines: Vec<&str> = include_str!("vectors/bot-notes.txt").lines().collect();
    assert!(lines.len() > 1000, "the vectors");
    for case in lines.chunks(2) {
        let (asked, want) = (case[0], case[1]);
        let (kind, rest) = asked.split_once(' ').expect("a case");
        let got = match kind {
            "status" => answer(bot_notes::status(&unhex(rest), &names)),
            "entry" => answer(bot_notes::entry(&unhex(rest), &names)),
            "kept" => {
                let (b, t) = rest.split_once(' ').expect("bytes and templates");
                let parts = bot_notes::parts(&text(t));
                answer(bot_notes::status_with(&unhex(b), &names, Some(&parts)))
            }
            "templates" => format!("= {}", bot_notes::templates(&text(rest))),
            "parts" => {
                let read = bot_notes::parts(&text(rest));
                let joined: Vec<String> = read.iter().map(|p| p.join("\u{1}")).collect();
                let s = joined.join("\u{2}");
                format!("= {}", s.bytes().map(|b| format!("{b:02x}")).collect::<String>())
            }
            _ => panic!("not a case: {asked}"),
        };
        assert_eq!(want, got, "{asked}");
    }
}
