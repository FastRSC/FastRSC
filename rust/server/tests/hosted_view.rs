//! The view's hosted parts against the Java server's (docs/hosted-engine.md): tests/vectors/HostedViewVectors.java wrote
//! hosted/hosted-view.txt from the Java classes, an outbox's mark and roll back, the NPC ids the world may hide, and
//! some ticks of ten players of the uranium world, among them a socket player and a hosted one whose views are checked,
//! a hosted one whose view keeps its NPCs alone and a socket player with two sessions attached beside its first. The
//! same steps run here, and every line is held to the Java server's.
//! A deliberate deviation (design §2, D-hosted-engine).
//!
//! The steps and the output's lines are HostedViewVectors.java's. A missing data root fails the test.

#![forbid(unsafe_code)]

mod support;

use fastrsc_prelogin::isaac::Isaac;
use fastrsc_server::fault::Fault;
use fastrsc_server::model::player::CacheValue;
use fastrsc_server::model::player::player::Attached;
use fastrsc_server::model::{ChatLine, GameWorld, MobRef, NpcId, Player, PlayerId};
use fastrsc_server::net::engine_frames::Out;
use fastrsc_server::protocol::client_profile::{ClientProfile, LoginLimits};
use fastrsc_server::protocol::hosted_generator;
use fastrsc_server::protocol::outbox::Outbox;
use fastrsc_server::rng::Streams;
use fastrsc_server::view::view_updater::{may_hide, npc_hidden};
use fastrsc_server::view::{PlayerView, ViewUpdater};
use fastrsc_world::spawn::{NpcLoc, SceneryLoc};
use std::collections::BTreeMap;

const VECTORS: &str = include_str!("vectors/hosted/hosted-view.txt");

const PLAYERS: usize = 10;
const TICKS: i32 = 20;

fn hex(b: &[u8]) -> String {
    if b.is_empty() {
        return "-".to_string();
    }
    b.iter().map(|v| format!("{v:02x}")).collect()
}

fn thrown(r: Result<impl Sized, Fault>) -> String {
    match r {
        Ok(_) => "-".to_string(),
        Err(e) => e.exception.to_string(),
    }
}

/// `marks()`: frames into an ISAAC family's outbox, a mark between them, more, the roll back, and what is taken.
fn marks(out: &mut Vec<String>) {
    let mut o = Outbox::new();
    let family = ClientProfile::of(235, LoginLimits::NONE, false).expect("235's profile").family;
    o.authentic(Isaac::new(&[0, 0, 0, 0]), family);
    o.begin(5);
    o.write_short(300);
    o.end();
    let m = o.mark().expect("a mark between frames");
    o.begin(79);
    o.write_int(7);
    o.end();
    o.begin(6);
    for i in 0..200 {
        o.write_byte(i);
    }
    o.end();
    out.push(format!("mark viewupdate {}", i32::from(o.sent_view_update())));
    o.roll_back(m).expect("a roll back between frames");
    out.push(format!("rollback viewupdate {}", i32::from(o.sent_view_update())));
    o.begin(9);
    o.write_byte(1);
    out.push(format!("mark in frame {}", thrown(o.mark())));
    out.push(format!("rollback in frame {}", thrown(o.roll_back(m))));
    o.end();
    out.push(format!("take {}", hex(&o.take())));
    out.push(format!("rollback past take {}", thrown(o.roll_back(m))));
}

fn chat(message: String) -> Option<ChatLine> {
    Some(ChatLine { message, recipient: None, muted: false, typed: true })
}

fn npc(world: &GameWorld, i: usize) -> NpcId {
    world.npcs[i].expect("an NPC at the index")
}

fn shift(world: &mut GameWorld, players: &[PlayerId], ks: [usize; 3], dx: i32) {
    for k in ks {
        let q = world.player_mut(players[k]);
        q.mob.x += dx;
        q.mob.teleporting = true;
        world.regions.moved_player(&mut world.players, players[k]);
    }
}

/// None in the public mode without the data root.
fn run() -> Option<Vec<String>> {
    let mut out = Vec::new();
    marks(&mut out);
    let hide: String = (0..1500).filter(|&id| may_hide(id)).map(|id| format!(" {id}")).collect();
    out.push(format!("mayhide{hide}"));

    let data_root = support::common::data_root()?;
    let loaded = fastrsc_server::boot::load(&data_root, "uranium.conf", &BTreeMap::new()).expect("the conf loads");
    let duration_tick = loaded.config.game.game_tick;
    let mut world = GameWorld::new(
        loaded.config,
        loaded.image,
        Streams::seeded(support::SEED),
        support::CLOCK_ORIGIN,
        duration_tick,
    );
    let mut updater = ViewUpdater::new(&world);
    let mut players = Vec::new();
    for k in 0..PLAYERS {
        let mut q = Player::new(format!("p{k}"), 500 + k as i64, 18, 14);
        q.index = k as i32;
        q.mob.x = 136 + (k as i32 % 5) * 2;
        q.mob.y = 666 + (k as i32 / 5) * 3;
        q.logged_in = true;
        let p = world.make_player(q);
        world.hold_player(p);
        world.regions.moved_player(&mut world.players, p);
        players.push(p);
    }
    world.player_mut(players[0]).view_checked = true;
    world.player_mut(players[1]).hosted = true;
    world.player_mut(players[1]).view_checked = true;
    world.player_mut(players[2]).hosted = true;
    world.player_mut(players[2]).view_npcs_only = true;
    world.player_mut(players[3]).attached.push(Attached {
        session: 1,
        out: Outbox::new(),
        view: Some(PlayerView::new()),
    });
    world.player_mut(players[3]).attached.push(Attached { session: 2, out: Outbox::new(), view: None });
    let loc = |id: i32, x: i32, y: i32, min_x: i32, max_x: i32, min_y: i32, max_y: i32| NpcLoc {
        id,
        start_x: x,
        start_y: y,
        min_x,
        max_x,
        min_y,
        max_y,
    };
    for i in 0..4 {
        world.register_npc(loc(11, 139 + i, 664, 137 + i, 141 + i, 662, 666)).expect("an NPC registers");
    }
    world.register_npc(loc(194, 142, 670, 140, 144, 668, 672)).expect("an NPC registers");
    world.register_npc(loc(826, 134, 670, 132, 136, 668, 672)).expect("an NPC registers");
    let items = [
        world.place_item(10, 5, false, None, 141, 669),
        world.place_item(20, 1, false, None, 137, 671),
        world.place_item(10, 9, false, Some(players[4]), 139, 667),
    ];
    for g in items {
        world.ground.hold(g);
    }
    for (x, y, direction, r#type) in [(145, 670, 2, 0), (133, 665, 0, 0), (146, 672, 1, 1)] {
        world.register_scenery(SceneryLoc { id: 1, x, y, direction, r#type }).expect("a scenery registers");
    }

    for t in 0..TICKS {
        if t % 3 == 1 {
            world.player_mut(players[5]).mob.chat = chat(format!("hi {t}"));
        }
        if t % 4 == 2 {
            world.player_mut(players[0]).mob.chat = chat(format!("me {t}"));
        }
        if t % 4 == 3 {
            world.player_mut(players[3]).mob.chat = chat(format!("three {t}"));
        }
        if t % 5 == 3 {
            let (n0, n2) = (npc(&world, 0), npc(&world, 2));
            world.npc_mut(n0).mob.chat = Some(ChatLine::said(format!("grr {t}"), None));
            world.npc_mut(n2).mob.chat = Some(ChatLine::said(format!("rrg {t}"), Some(MobRef::Player(players[1]))));
        }
        if t == 4 || t == 11 {
            let q = world.player_mut(players[6]);
            q.mob.x += 1;
            q.mob.has_moved = true;
            world.regions.moved_player(&mut world.players, players[6]);
            let n = npc(&world, 1);
            let s = world.npc_mut(n);
            s.mob.x += 1;
            s.mob.has_moved = true;
            world.regions.moved(&mut world.npc_arena, n);
        }
        if t == 5 {
            for k in [0, 1] {
                world.player_mut(players[k]).cache.put("ned_hired", CacheValue::Bool(true));
            }
        }
        if t == 6 {
            world.player_mut(players[1]).out.raw(&[1, 2, 3]);
            world.player_mut(players[1]).appearance_changed = true;
            world.player_mut(players[3]).appearance_changed = true;
        }
        if t == 7 {
            updater.keep_heard(true);
        }
        if t == 10 {
            world.player_mut(players[1]).mob.chat = chat(format!("mid {t}"));
            let n0 = npc(&world, 0);
            world.npc_mut(n0).mob.chat = Some(ChatLine::said(format!("mid {t}"), None));
            updater.player_appearances_now(&mut world, players[1]).expect("the appearances");
            updater.npc_appearances_now(&mut world, players[1]).expect("the NPC appearances");
            updater.player_appearances_now(&mut world, players[3]).expect("the appearances");
            updater.npc_appearances_now(&mut world, players[3]).expect("the NPC appearances");
            updater.npc_appearances_now(&mut world, players[2]).expect("the NPC appearances");
            for k in [1, 2, 3] {
                out.push(format!("{t} now {k} {}", hex(&world.player_mut(players[k]).out.take())));
            }
            out.push(format!("{t} now 3 a0 {}", hex(&world.player_mut(players[3]).attached[0].out.take())));
        }
        if t == 12 {
            world.keep_npcs_only_view(players[0]);
            world.reset_view(players[4]);
        }
        if t == 14 {
            shift(&mut world, &players, [2, 3, 8], 40);
        }
        if t == 16 {
            world.player_mut(players[7]).logged_in = false;
        }
        if t == 17 {
            shift(&mut world, &players, [2, 3, 8], -40);
        }
        if t == 18 {
            updater.keep_heard(false);
        }

        updater.start_updates(&mut world);
        for (k, &p) in players.iter().enumerate() {
            updater.send_update_packets(&mut world, p).expect("the view updates");
            let q = world.player_mut(p);
            out.push(format!("{t} out {k} {}", hex(&q.out.take())));
            for (i, a) in q.attached.iter_mut().enumerate() {
                out.push(format!("{t} out {k} a{i} {}", hex(&a.out.take())));
            }
        }
        for (k, &p) in players.iter().enumerate() {
            let mut o = Out::with_capacity(64);
            if k == 1 {
                world.view_check(p, &mut o, hosted_generator::VIEW_CHECK).expect("the check");
                out.push(format!("{t} check {k} {}", hex(o.as_slice())));
            } else {
                world.view_seen(p, &mut o).expect("the view seen");
                out.push(format!("{t} seen {k} {}", hex(o.as_slice())));
            }
            for i in 0..world.player(p).attached.len() {
                if let Some(mut v) = world.player_mut(p).attached[i].view.take() {
                    let mut a = Out::with_capacity(64);
                    v.seen(&world, &mut a).expect("the attached view seen");
                    world.player_mut(p).attached[i].view = Some(v);
                    out.push(format!("{t} seen {k} a{i} {}", hex(a.as_slice())));
                }
            }
        }
        let mut hidden = format!("{t} hidden");
        for &p in &players {
            for i in 0..world.npc_count {
                if let Some(n) = world.npcs[i]
                    && may_hide(world.npc(n).id)
                {
                    hidden.push_str(&format!(" {}", npc_hidden(&world, n, p)));
                }
            }
        }
        out.push(hidden);

        for &p in &players {
            let q = world.player_mut(p);
            q.mob.has_moved = false;
            q.appearance_changed = false;
            q.mob.teleporting = false;
            q.mob.chat = None;
        }
        for i in 0..world.npc_count {
            if let Some(n) = world.npcs[i] {
                let m = &mut world.npc_mut(n).mob;
                m.has_moved = false;
                m.chat = None;
            }
        }
        world.advance_tick();
        world.sweep();
    }
    Some(out)
}

#[test]
fn the_hosted_views_are_the_java_servers() {
    let Some(got) = run() else { return };
    let want: Vec<&str> = VECTORS.lines().collect();
    for (i, (w, g)) in want.iter().zip(&got).enumerate() {
        assert_eq!(g, w, "line {}", i + 1);
    }
    assert_eq!(got.len(), want.len(), "the lines");
}
