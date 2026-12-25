//! `CardGoldenTest`, translated: the cards draw a fixed crowd exactly as they did: a live crowd of players, NPCs and
//! ground items on the test data root's Coleslaw realm with the client's own cache, at several angles, zooms and sizes
//! (the fixture's scene.json), the building the crowd stands in open and the others roofed; the first two of them on its
//! Uranium realm, whose client draws from the authentic sprites; a door opened and a fire lit on the Coleslaw realm
//! (scenery.json); and players and NPCs walking between tiles in their walk-cycle frames, fighting in their combat
//! frames, under a line, an action bubble, hits bars and hit splats (motion.json), the first card of them on the Uranium
//! realm too; and players' skulls, projectiles in flight between players and NPCs and teleport bubbles (events.json),
//! the first card of them on the Uranium realm too. Each card is compared pixel for pixel with its golden image, the
//! Java build's (web/src/test/resources/fastrsc/web/map/card3d/fixture/golden/). Any pixel that differs fails it; the
//! cards drawn are left in the target's tmp/card3d-golden/ to look at.

#[path = "../../world/tests/common/mod.rs"]
mod common;

use std::path::{Path, PathBuf};
use std::rc::Rc;

use fastrsc_realm_http::card3d::card_encoder;
use fastrsc_realm_http::card3d::card_render::Inputs;
use fastrsc_realm_http::card3d::card_scene::CardScene;
use fastrsc_realm_http::card3d::card_tool;

const CONF: &str = "rsccoleslaw.conf";
/// The authentic realm's conf: no custom sprites.
const AUTHENTIC_CONF: &str = "uranium.conf";

/// The client's own cache, the one its browser build bakes.
fn client_cache() -> PathBuf {
    PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../clients/openrsc/Client_Base/Cache"))
}

fn fixture() -> PathBuf {
    PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../web/src/test/resources/fastrsc/web/map/card3d/fixture"))
}

fn drawn_dir() -> PathBuf {
    Path::new(env!("CARGO_TARGET_TMPDIR")).join("card3d-golden")
}

/// The cards of `scene` on realm `conf` that differ from their golden images in `golden`; none without the data root
/// in the public mode.
fn unlike(conf: &str, scene: &CardScene, golden: &str, drawn_prefix: &str) -> Vec<String> {
    let Some(root) = common::data_root() else { return Vec::new() };
    let cache = client_cache();
    let input = Inputs::of(Some(&root), Some(Path::new(conf)), Some(&cache)).expect("the card's inputs");
    let drawn = drawn_dir();
    std::fs::create_dir_all(&drawn).expect("the drawn cards' directory");
    let defs = input.defs().expect("the definitions");
    let cards = card_tool::cards(&input, Rc::new(defs), scene).expect("the cards");
    let mut failed = Vec::new();
    for c in &scene.cards {
        let name = card_tool::name(c);
        let card = &cards.iter().find(|(n, _)| *n == name).expect("the card").1;
        std::fs::write(drawn.join(format!("{drawn_prefix}{name}")), card_encoder::png(card)).expect("the drawn card");
        let golden_file = fixture().join(golden).join(&name);
        if !golden_file.is_file() {
            failed.push(format!("{golden}/{name}: no golden image"));
            continue;
        }
        let (w, h, image) = card_encoder::read_png_argb(&golden_file).expect("the golden image");
        assert_eq!(format!("{}x{}", c.w, c.h), format!("{w}x{h}"), "{name}");
        let mut differ = 0;
        for y in 0..c.h as usize {
            for x in 0..c.w as usize {
                if (card.get_rgb(x, y) & 0xFF_FFFF) != (image[y * w + x] & 0xFF_FFFF) {
                    differ += 1;
                }
            }
        }
        if differ > 0 {
            failed.push(format!("{golden}/{name}: {differ} px differ"));
        }
    }
    failed
}

fn read(file: &str) -> CardScene {
    CardScene::read(&fixture().join(file)).expect("the fixture")
}

fn message() -> String {
    format!("cards unlike their golden images (drawn into {})", drawn_dir().display())
}

#[test]
fn every_card_matches_its_golden_image() {
    let scene = read("scene.json");
    assert!(scene.cards.len() >= 6, "the fixture's cards");
    assert_eq!(Vec::<String>::new(), unlike(CONF, &scene, "golden", ""), "{}", message());
}

#[test]
fn an_authentic_realms_cards_match_their_golden_images() {
    let all = read("scene.json");
    let scene = all.with_cards(all.cards[0..2].to_vec());
    assert_eq!(Vec::<String>::new(), unlike(AUTHENTIC_CONF, &scene, "golden/uranium", "uranium-"), "{}", message());
}

#[test]
fn a_card_draws_the_worlds_scenery_as_it_stands_now() {
    let scene = read("scenery.json");
    assert_eq!(2, scene.scenery.len(), "a door opened and a fire lit");
    assert_eq!(Vec::<String>::new(), unlike(CONF, &scene, "golden/scenery", "scenery-"), "{}", message());
}

#[test]
fn a_card_draws_mobs_walking_and_fighting_and_what_is_over_them() {
    let scene = read("motion.json");
    assert_eq!(Vec::<String>::new(), unlike(CONF, &scene, "golden/motion", "motion-"), "{}", message());
    let first = scene.with_cards(scene.cards[0..1].to_vec());
    assert_eq!(
        Vec::<String>::new(),
        unlike(AUTHENTIC_CONF, &first, "golden/motion/uranium", "motion-uranium-"),
        "{}",
        message()
    );
}

#[test]
fn a_card_draws_skulls_projectiles_and_teleport_bubbles() {
    let scene = read("events.json");
    assert_eq!(3, scene.shots.len(), "an arrow at an NPC, a spell back and a spell at a player");
    assert_eq!(2, scene.bubbles.len(), "a teleport and a telegrab");
    assert_eq!(Vec::<String>::new(), unlike(CONF, &scene, "golden/events", "events-"), "{}", message());
    let first = scene.with_cards(scene.cards[0..1].to_vec());
    assert_eq!(
        Vec::<String>::new(),
        unlike(AUTHENTIC_CONF, &first, "golden/events/uranium", "events-uranium-"),
        "{}",
        message()
    );
}
