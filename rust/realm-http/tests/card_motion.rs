//! `CardMotionTest`, translated: the cards' players and NPCs as the public's game client has them between the feed's
//! frames: a mob walks from the tile it was sent to the next at the client's pace, through a full snapshot too, and is
//! placed afresh when it shows again after a stretch the public is not sent; its line, bubble, hits bar and splat show
//! for as long as the client shows each, timed from when the frame of its tick was read, the bar as of the hit, and none
//! from before the public held the mob, nor one a full snapshot brings.

use std::collections::HashSet;

use fastrsc_client_render::render::mob_gait::FRAME_MS;
use fastrsc_client_render::render::overhead::Overhead;
use fastrsc_map::feed_world::{DIALOGUE, FeedWorld, OPTED_OUT, TILE_UNITS};
use fastrsc_map::json::Node;
use fastrsc_map::row::COLUMNS;
use fastrsc_map::view_scope::hidden_tile;
use fastrsc_realm_http::card3d::card_render::{Kind, Mob, PLAYER_QUARTER, drawn_step};
use fastrsc_realm_http::realm_card3d::{self, TILE_WALK_MS};

const LOOK: &str = "1,2,3,0,0,0,0,0,0,0,0,0|2,8,14,0";
const TILE: i32 = TILE_UNITS;
const READ: i64 = 1_000_000;

/// The walk cycle's frames by quarter (mudclient.java:398).
const WALK: [i32; 4] = [0, 1, 2, 1];

fn columns() -> String {
    format!("[{}]", COLUMNS.iter().map(|c| format!("\"{c}\"")).collect::<Vec<_>>().join(","))
}

fn hello() -> String {
    format!(
        "{{\"e\":\"hello\",\"d\":{{\"world\":1,\"realm\":\"r\",\"name\":\"W1\",\"interval\":1,\"columns\":{}}}}}",
        columns()
    )
}

fn apply_to(w: &mut FeedWorld, read_ms: i64, frame: &str) {
    let _ = w.apply_json(&Node::parse(frame).expect("JSON"), read_ms);
}

fn player(key: i32, x: i32, z: i32, dir: i32, flags: i64) -> String {
    format!("[{key},0,{x},{z},\"Walker\",{dir},null,99,99,90,\"{LOOK}\",null,null,null,null,null,null,null,{flags}]")
}

fn npc(key: i32, x: i32, z: i32, dir: i32) -> String {
    format!("[{key},95,{x},{z},\"Man\",{dir},null,7,7,2]")
}

fn tick(tick: i64, full: bool, players: &str, npcs: &str) -> String {
    format!(
        "{{\"e\":\"tick\",\"d\":{{\"tick\":{tick}{},\"players\":{{{players}}},\"npcs\":{{{npcs}}}}}}}",
        if full { ",\"full\":true" } else { "" }
    )
}

fn centre(tile: i32) -> i32 {
    tile * TILE + TILE / 2
}

struct Test {
    world: FeedWorld,
}

impl Test {
    fn new() -> Test {
        Test { world: FeedWorld::walking(1) }
    }

    fn apply(&mut self, read_ms: i64, frame: &str) {
        apply_to(&mut self.world, read_ms, frame);
    }

    fn start(&mut self, players: &str, npcs: &str) {
        self.apply(READ, &hello());
        self.apply(READ, &tick(100, true, &format!("\"u\":[{players}]"), &format!("\"u\":[{npcs}]")));
    }

    fn mob(&self, kind: Kind, now_ms: i64) -> Mob {
        realm_card3d::mobs(&self.world, now_ms).into_iter().find(|m| m.kind == kind).expect("the mob")
    }
}

#[test]
fn a_mob_walks_between_tiles_at_the_clients_pace_and_stands_in_the_stride_it_stopped_in() {
    let mut t = Test::new();
    t.start(&player(0, 130, 652, 4, 0), &npc(0, 140, 652, 4));
    t.apply(READ + 640, &tick(101, false, "\"p\":[[0,2,131,5,2]]", "\"p\":[[0,3,651,5,0]]"));
    let p = t.mob(Kind::Player, READ + 640 + 16 * FRAME_MS);
    assert_eq!(centre(130) + 64, p.unit_x, "half way to the next tile after 16 frames");
    assert_eq!(centre(652), p.unit_z);
    assert_eq!(131, p.x, "half way is the next tile's edge");
    assert_eq!(16, p.step_frame);
    assert_eq!(2, p.dir, "facing the way it walks");
    let n = t.mob(Kind::Npc, READ + 640 + 8 * FRAME_MS);
    assert_eq!(centre(652) - 32, n.unit_z);
    assert_eq!(0, n.dir, "north");

    let stopped = t.mob(Kind::Player, READ + 640 + 100 * FRAME_MS);
    assert_eq!(centre(131), stopped.unit_x);
    assert_eq!(32, stopped.step_frame, "in the stride it stopped in");

    t.apply(
        READ + 1_280,
        &tick(
            102,
            true,
            &format!("\"u\":[{}]", player(0, 132, 652, 2, 0)),
            &format!("\"u\":[{}]", npc(0, 140, 651, 0)),
        ),
    );
    let on = t.mob(Kind::Player, READ + 1_280 + 8 * FRAME_MS);
    assert_eq!(centre(131) + 32, on.unit_x, "a full snapshot walks it on");
    assert_eq!(40, on.step_frame);
}

/// A crowd of players setting out together, the feed sending each a tile on at every frame, the frames read at the live
/// feeds' gaps (a 640 ms tick's and a 430 ms tick's, each with its jitter): each is drawn between tiles at nearly every
/// client frame of its walk and in a stride at every one of them, never the standing frame, and the crowd's strides are
/// spread, where the client has them all in the same frame at once.
#[test]
fn a_crowd_sent_a_tile_every_frame_at_the_live_gaps_is_drawn_mid_stride_out_of_step() {
    let crowd = 8;
    let all_gaps: [&[i64]; 2] = [&[620, 660, 600, 700, 580, 640], &[420, 440, 400, 460, 430]];
    for gaps in all_gaps {
        let mut w = FeedWorld::walking(1);
        apply_to(&mut w, READ, &hello());
        let rows = (0..crowd).map(|k| player(k, 130, 652 + k, 2, 0)).collect::<Vec<_>>().join(",");
        apply_to(&mut w, READ, &tick(100, true, &format!("\"u\":[{rows}]"), ""));
        let mut read = READ;
        let (mut frames, mut between, mut standing, mut in_step, mut instants) = (0, 0, 0, 0, 0);
        for i in 1..=30i64 {
            let next = read + gaps[i as usize % gaps.len()];
            let mut at = read;
            while at < next {
                if i >= 3 {
                    let mut drawn = HashSet::new();
                    for p in realm_card3d::mobs(&w, at) {
                        if p.kind != Kind::Player {
                            continue;
                        }
                        let step = drawn_step(p.step_frame, PLAYER_QUARTER, p.phase, p.walking);
                        let frame = WALK[(step / PLAYER_QUARTER % 4) as usize];
                        drawn.insert(frame);
                        frames += 1;
                        if p.unit_x != centre(p.x) {
                            between += 1;
                            if frame == 0 {
                                standing += 1;
                            }
                        }
                    }
                    instants += 1;
                    if drawn.len() == 1 {
                        in_step += 1;
                    }
                }
                at += FRAME_MS;
            }
            read = next;
            let steps = (0..crowd).map(|k| format!("[{k},2,{}]", 130 + i)).collect::<Vec<_>>().join(",");
            apply_to(&mut w, read, &tick(100 + i, false, &format!("\"p\":[{steps}]"), ""));
        }
        let at = format!("{} ms gaps: ", gaps[0]);
        assert!(between >= frames * 9 / 10, "{at}{between} of {frames} drawn between tiles");
        assert_eq!(0, standing, "{at}drawn in the standing frame between tiles");
        assert!(in_step < instants / 2, "{at}the crowd all in one frame at {in_step} of {instants}");
    }
}

#[test]
fn a_mob_that_stopped_stands_in_its_shifted_stride_and_one_that_never_walked_is_not_walking() {
    let mut t = Test::new();
    t.start(&player(0, 130, 652, 4, 0), &npc(0, 140, 652, 4));
    let still = t.mob(Kind::Player, READ + 5_000);
    assert!(!still.walking, "never sent another tile");
    t.apply(READ + 640, &tick(101, false, "\"p\":[[0,2,131]]", ""));
    let stopped = t.mob(Kind::Player, READ + 640 + 2 * TILE_WALK_MS);
    assert!(!stopped.walking, "a tile's walk after it was sent on");
    assert_eq!(32, stopped.step_frame, "the client's step frame, kept");
    assert_eq!(realm_card3d::phase("players", 0), stopped.phase);
    assert_eq!(
        (32 / 6 + stopped.phase).rem_euclid(4) * 6,
        drawn_step(32, PLAYER_QUARTER, stopped.phase, false),
        "a stopped mob keeps its stride, moved on by its phase"
    );
}

#[test]
fn a_mob_the_public_is_not_sent_is_placed_afresh_when_it_shows_again() {
    let mut t = Test::new();
    t.start(&player(0, 130, 652, 4, 0), &npc(0, 140, 652, 4));
    t.apply(READ + 640, &tick(101, false, &format!("\"p\":[[0,18,{OPTED_OUT},2,131]]"), ""));
    assert!(realm_card3d::mobs(&t.world, READ + 700).iter().all(|m| m.kind != Kind::Player), "not drawn while hidden");
    assert!(t.world.gait("players", 0, READ + 700).is_none());
    t.apply(READ + 1_280, &tick(102, false, "\"p\":[[0,18,0,2,132]]", ""));
    let p = t.mob(Kind::Player, READ + 1_280 + 8 * FRAME_MS);
    assert_eq!(centre(132), p.unit_x, "placed where it shows, not walked from where it hid");
    assert_eq!(0, p.step_frame);

    assert!(hidden_tile(205, 430));
    t.apply(READ + 1_920, &tick(103, false, "\"p\":[[0,2,205,3,430]]", ""));
    assert!(t.world.gait("players", 0, READ + 2_000).is_none(), "on a hidden tile");
    t.apply(READ + 2_560, &tick(104, false, &format!("\"u\":[{}]", player(0, 133, 652, 4, 0)), ""));
    assert_eq!(centre(133), t.mob(Kind::Player, READ + 2_600).unit_x);
}

#[test]
fn a_line_a_bubble_a_bar_and_a_splat_show_as_long_as_the_client_shows_them() {
    let mut t = Test::new();
    t.start(&player(0, 130, 652, 4, DIALOGUE), &npc(0, 140, 652, 4));
    t.apply(
        READ + 640,
        &tick(
            101,
            false,
            "\"p\":[[0,14,\"Hello\",15,101,16,156,17,101,7,50,12,4,13,101]]",
            &format!("\"p\":[[0,7,3,12,4,13,101,14,\"Hi\",15,101,18,{DIALOGUE}]]"),
        ),
    );
    let p = t.mob(Kind::Player, READ + 640 + 500).over;
    assert_eq!(Overhead::new(Some("Hello".into()), 156, 15, 4), p, "the bar's steps of 30 from the public's hits");
    let n = t.mob(Kind::Npc, READ + 640 + 500).over;
    assert_eq!(Overhead::new(Some("Hi".into()), -1, 12, 4), n, "3 of 7 hits: 12 steps of 30; an NPC has no bubble");

    let later = t.mob(Kind::Player, READ + 640 + 1_000).over;
    assert_eq!(-1, later.damage, "the splat shows for 50 frames");
    assert_eq!(15, later.health_step);
    let gone = t.mob(Kind::Player, READ + 640 + 3_000).over;
    assert!(gone.message.is_none(), "a line shows for 150 frames");
    assert_eq!(-1, gone.bubble_item);
    assert_eq!(15, gone.health_step, "the bar for 200");
    assert_eq!(-1, t.mob(Kind::Player, READ + 640 + 4_000).over.health_step);
}

#[test]
fn the_bar_is_as_of_the_hit() {
    let mut t = Test::new();
    t.start(&player(0, 130, 652, 4, 0), &npc(0, 140, 652, 4));
    t.apply(READ + 640, &tick(101, false, "\"p\":[[0,7,50,12,4,13,101]]", ""));
    t.apply(READ + 1_280, &tick(102, false, "\"p\":[[0,7,99]]", ""));
    assert_eq!(
        15,
        t.mob(Kind::Player, READ + 1_300).over.health_step,
        "the client learns a mob's hits only with a hit"
    );
}

#[test]
fn nothing_from_a_hidden_stretch_shows() {
    let mut t = Test::new();
    assert!(hidden_tile(205, 430));
    t.start(&player(0, 205, 430, 4, DIALOGUE), &npc(0, 140, 652, 4));
    t.apply(READ + 640, &tick(101, false, "\"p\":[[0,14,\"Help\",15,101,16,156,17,101,7,50,12,4,13,101]]", ""));
    t.apply(READ + 1_280, &tick(102, false, "\"p\":[[0,2,130,3,652]]", ""));
    assert_eq!(
        Overhead::none(),
        t.mob(Kind::Player, READ + 1_300).over,
        "no line, bubble, bar or splat from the wilderness"
    );

    let full = player(0, 130, 652, 4, DIALOGUE).replace(
        &format!("null,null,null,null,null,null,null,{DIALOGUE}"),
        &format!("null,3,102,\"Psst\",102,null,null,{DIALOGUE}"),
    );
    t.apply(READ + 1_920, &tick(103, true, &format!("\"u\":[{full}]"), ""));
    assert_eq!(
        Overhead::none(),
        t.mob(Kind::Player, READ + 1_940).over,
        "none a full snapshot brings: it may have come while the mob was hidden"
    );
}

#[test]
fn a_line_said_in_public_chat_is_not_drawn() {
    let mut t = Test::new();
    t.start(&player(0, 130, 652, 4, 0), &npc(0, 140, 652, 4));
    t.apply(READ + 640, &tick(101, false, "\"p\":[[0,14,\"Selling\",15,101]]", ""));
    assert!(t.mob(Kind::Player, READ + 700).over.message.is_none());
}
