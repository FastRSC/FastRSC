//! LocalSourceShapesTest: the website's answers and hub events that the self-hosted engine's local page reads, held to
//! the shapes in `bot-lang-rs/engine/tests/vectors/local-source-shapes.json`, which the engine's local source is held
//! to as well (docs/self-hosted-bots.md §5.1): a bot of `/api/me/hosted`, a file of `/api/me/scripts`, and the map
//! hub's `bot` and `botStatus` events. A shape is each object's keys and each value's JSON type, a null matching any;
//! the notes' and the script's own JSON (status, log entries, templates, variables) are their own tests', and a bot's
//! files, by path, are of their kind alone.

use std::collections::BTreeMap;

use fastrsc_admin::hosted_bots::Bot;
use fastrsc_admin::script_files::File;
use fastrsc_map::json::Node;
use fastrsc_server::net::bot_watch::{self, Part};
use fastrsc_server::net::engine_frames::{STATE_RUNNING, TURN_RAN};
use fastrsc_web::records;

const VECTORS: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../bot-lang-rs/engine/tests/vectors/local-source-shapes.json"
));
const OPAQUE: [&str; 5] = ["status", "templates", "vars", "entries", "files"];

#[derive(Debug, PartialEq)]
enum Shape {
    Kind(&'static str),
    Object(BTreeMap<String, Shape>),
    Array(Option<Box<Shape>>),
}

/// `v`'s shape: each object's keys sorted, each value's type, an array's by its first element.
fn shape(key: &str, v: &Node) -> Shape {
    match v {
        Node::Null => Shape::Kind("null"),
        _ if OPAQUE.contains(&key) => Shape::Kind(v.kind()),
        Node::Object(fields) => Shape::Object(fields.iter().map(|(k, f)| (k.clone(), shape(k, f))).collect()),
        Node::Array(items) => Shape::Array(items.first().map(|f| Box::new(shape("", f)))),
        _ => Shape::Kind(v.kind()),
    }
}

fn same(name: &str, json: &str) {
    let vectors = Node::parse(VECTORS).expect("the vectors");
    let got = Node::parse(json).expect("the answer");
    assert_eq!(shape("", vectors.path(name)), shape("", &got), "{name}: {json}");
}

#[test]
fn a_hosted_bot_and_a_script_file_are_as_the_local_page_reads_them() {
    let bot = Bot {
        realm: "kimchi".into(),
        character: "Wren".into(),
        world: 1,
        entry: "woodcutter.ts".into(),
        files: vec![("woodcutter.ts".into(), 3)],
        program: "p1".into(),
        running: true,
        generation: 2,
        state: "running".into(),
        reason: String::new(),
        state_ms: 1_700_000_000_000,
        api: 4,
        update_error: String::new(),
        last_status: None,
    };
    same("hostedBot", &records::bot(&bot).to_json());
    let file = File {
        path: "woodcutter.ts".into(),
        version: 3,
        bytes: 120,
        updated_ms: 1_700_000_000_000,
        api: 4,
        stuck: String::new(),
    };
    same("scriptFile", &records::script_file(&file).to_json());
}

#[test]
fn the_hubs_bot_and_bot_status_events_are_as_the_local_page_reads_them() {
    let p = Part {
        name: "Wren".into(),
        world: 1,
        tick: 10,
        full: true,
        state: STATE_RUNNING,
        why: String::new(),
        turn: TURN_RAN,
        taken: 5,
        bucket: 100,
        lines: vec![["public".into(), "Ann".into(), "hi".into()]],
        vars: Some("{}".into()),
        status: Some("{\"md\":false,\"lines\":[]}".into()),
        log_whole: true,
        log: Some(Vec::new()),
        program: Some("p1".into()),
        templates: Some("[]".into()),
    };
    same("bot", &bot_watch::json(&p));
    same("botStatus", &bot_watch::status_json(&p));
}
