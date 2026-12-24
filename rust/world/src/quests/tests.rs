#![cfg(test)]

use std::collections::BTreeMap;

use fastrsc_java::string;

use super::quest_list::LEGENDS_QUEST;
use super::{Quest, QuestList};
use crate::config::{ConfSettings, ConfigParser, ServerConfig};
use crate::testing::TempDir;

/// Uranium's and Coleslaw's quest lists differ in `want_custom_quests` alone.
fn config(custom_quests: bool) -> ServerConfig {
    let dir = TempDir::new();
    let settings = BTreeMap::from([("want_custom_quests".to_string(), custom_quests.to_string())]);
    ConfigParser::parse(&ConfSettings::new(settings), dir.path(), "test.conf").expect("a config")
}

fn registered(custom_quests: bool) -> QuestList {
    QuestList::registered(&config(custom_quests)).expect("a quest list")
}

#[test]
fn every_quest_id_once() {
    let mut ids: Vec<i32> = QuestList::plugins().iter().map(|q| q.id).collect();
    ids.sort();
    assert_eq!((0..=51).collect::<Vec<i32>>(), ids);
}

#[test]
fn the_table_is_in_plugin_jar_order() {
    let paths: Vec<String> = QuestList::plugins().iter().map(|q| q.plugin.replace('.', "/") + ".class").collect();
    let mut sorted = paths.clone();
    sorted.sort_by(|a, b| string::compare_to(a, b).cmp(&0));
    assert_eq!(sorted, paths);
    assert_eq!("Dragon slayer", QuestList::plugins()[4].name, "class DragonSlayer sorts after Dorics, id 16 after 3");
}

#[test]
fn custom_quests_need_want_custom_quests() {
    assert_eq!(QuestList::plugins(), registered(true).quests());
    let authentic = registered(false);
    let kept: Vec<Quest> = QuestList::plugins().iter().filter(|q| q.id <= LEGENDS_QUEST).cloned().collect();
    assert_eq!(kept, authentic.quests());
    assert_eq!(50, authentic.quests().len());
    assert_eq!(
        vec![51, 50],
        registered(true).quests()[50..52].iter().map(|q| q.id).collect::<Vec<i32>>(),
        "Peeling the Onion's class sorts first"
    );
}

#[test]
fn get_is_by_id_and_throws_for_a_quest_not_registered() {
    assert_eq!("Dragon slayer", registered(false).get(16).expect("a quest").name);
    assert_eq!("Rune mysteries (members)", registered(true).get(50).expect("a quest").name);
    let e = registered(false).get(50).unwrap_err();
    assert_eq!("java.lang.IllegalArgumentException", e.exception);
    assert_eq!(Some("No quest found"), e.message.as_deref());
}

/// `ActionSender.sendQuestInfo` with every stage 0, a player's stage when it has none
/// (`ActionSender.java:1158-1178`, `Player.java:1419-1424`), written by `PayloadCustomGenerator` (`:335-345`) and
/// framed for the custom client: the frame's length, its opcode, the payload (`RSCProtocolEncoderMain.java:37-45`).
fn frame(list: &QuestList) -> Vec<u8> {
    let mut payload = vec![0u8, list.quests().len() as u8];
    for q in list.quests() {
        payload.extend_from_slice(&q.id.to_be_bytes());
        payload.extend_from_slice(&0i32.to_be_bytes());
        // PacketBuilder.writeString: String.getBytes() in the default charset, then a line feed
        // (PacketBuilder.java:166-170). Every name is ASCII.
        payload.extend_from_slice(q.name.as_bytes());
        payload.push(10);
    }
    let mut frame = ((payload.len() + 3) as u16).to_be_bytes().to_vec();
    frame.push(5);
    frame.extend_from_slice(&payload);
    frame
}

/// The frame the reference sent, from the Java module's test resources.
fn recorded(text: &str) -> Vec<u8> {
    let hex: String =
        text.split('\n').filter(|line| !line.starts_with('#')).map(|line| line.replace(' ', "")).collect();
    (0..hex.len()).step_by(2).map(|i| u8::from_str_radix(&hex[i..i + 2], 16).expect("two hex digits")).collect()
}

macro_rules! recording {
    ($name:literal) => {
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../world/src/test/resources/fastrsc/world/quests/",
            $name
        ))
    };
}

#[test]
fn uranium_matches_the_recorded_frame() {
    assert_eq!(recorded(recording!("send-quests-uranium.hex")), frame(&registered(false)));
}

#[test]
fn coleslaw_matches_the_recorded_frame() {
    assert_eq!(recorded(recording!("send-quests-coleslaw.hex")), frame(&registered(true)));
}
