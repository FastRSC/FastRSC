//! What the vector tests share: a world built as their Java generators build one, and a line-by-line comparison.

#![allow(dead_code)]

#[path = "../../../world/tests/common/mod.rs"]
pub mod common;

use fastrsc_server::model::GameWorld;
use fastrsc_server::model::game_world::Log;
use fastrsc_server::rng::Streams;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

pub const SEED: i64 = 20260112;
pub const CLOCK_ORIGIN: i64 = 1_750_000_000_000;

/// The lines a test has written, the world's log among them.
pub type Out = Rc<RefCell<Vec<String>>>;

struct Lines(Out);

impl Log for Lines {
    /// The line without the world's "[name] tick n: ".
    fn line(&self, text: &str) {
        let at = text.find("] tick ").expect("a world's log line");
        let rest = &text[at..];
        let line = &rest[rest.find(": ").expect("a world's log line") + 2..];
        self.0.borrow_mut().push(format!("log {line}"));
    }
}

/// `new GameWorld(config, image, Streams.seeded(SEED), CLOCK_ORIGIN, config.game().gameTick())` of the conf, not populated, logging to
/// `out`; none in public mode without the data root.
pub fn world(conf: &str, out: &Out) -> Option<GameWorld> {
    let data_root = common::data_root()?;
    let loaded = fastrsc_server::boot::load(&data_root, conf, &BTreeMap::new()).expect("the conf loads");
    let duration_tick = loaded.config.game.game_tick;
    let mut world = GameWorld::new(loaded.config, loaded.image, Streams::seeded(SEED), CLOCK_ORIGIN, duration_tick);
    log_to(&mut world, out);
    Some(world)
}

/// The world's log into `out`, each line as "log " and its text.
pub fn log_to(world: &mut GameWorld, out: &Out) {
    world.log_to(Box::new(Lines(out.clone())));
}

/// Fails at the first line that differs, with the lines before it.
pub fn same(name: &str, expected: &str, actual: &[String]) {
    let expected: Vec<&str> = expected.lines().collect();
    for (i, e) in expected.iter().enumerate() {
        let a = actual.get(i).map(String::as_str);
        if a != Some(*e) {
            let from = i.saturating_sub(12);
            panic!(
                "{name}: line {} differs\n  Java: {e}\n  Rust: {}\nbefore it:\n{}",
                i + 1,
                a.unwrap_or("<nothing>"),
                expected[from..i].join("\n")
            );
        }
    }
    assert_eq!(expected.len(), actual.len(), "{name}: Rust wrote more: {:?}", actual.get(expected.len()));
}
