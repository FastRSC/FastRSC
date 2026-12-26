//! A viewer past its client's lists, a deliberate deviation (design §2, U257): of the ground items in range, an
//! authentic client is shown its own and then the nearest, at most 393; of the scenery, the map's and then the
//! nearest, at most 1,500, those placed since the boot, as fires are, shown last. The view checks each pass against
//! the walk and the full pass itself (its test capability). A view under the lists sends what a client of no such
//! limits is sent.

#![forbid(unsafe_code)]

mod support;

use fastrsc_prelogin::isaac::Isaac;
use fastrsc_server::model::{GameWorld, ItemId, ObjectId, Player, PlayerId};
use fastrsc_server::net::engine_frames::Out;
use fastrsc_server::protocol::client_profile::{ClientProfile, LoginLimits};
use fastrsc_server::view::ViewUpdater;
use fastrsc_world::spawn::SceneryLoc;
use std::rc::Rc;

const BONES: i32 = 20;
const FIRE: i32 = 97;
/// Varrock's west bank, among buildings, where the map's scenery stands about.
const BANK: (i32, i32) = (150, 505);

fn world(populated: bool) -> Option<(GameWorld, ViewUpdater)> {
    let out = support::Out::default();
    let mut world = support::world("uranium.conf", &out)?;
    if populated {
        world.populate().expect("the world populates");
    }
    let mut updater = ViewUpdater::new(&world);
    updater.check_packed(true);
    Some((world, updater))
}

/// A 235 client's player at (`x`, `y`), of `profile` or the family's own.
fn viewer(world: &mut GameWorld, k: i32, x: i32, y: i32, profile: Option<ClientProfile>) -> PlayerId {
    let mut q = Player::new(format!("v{k}"), 900 + i64::from(k), 18, 14);
    q.index = k;
    q.mob.x = x;
    q.mob.y = y;
    q.logged_in = true;
    let profile = profile.unwrap_or_else(|| ClientProfile::of(235, LoginLimits::NONE, false).expect("235"));
    q.out.authentic(Isaac::new(&[0, 0, 0, 0]), profile.family);
    q.profile = Rc::new(profile);
    let p = world.make_player(q);
    world.hold_player(p);
    world.regions.moved_player(&mut world.players, p);
    p
}

/// One tick's view of `p`: what its outbox took.
fn tick(world: &mut GameWorld, updater: &mut ViewUpdater, p: PlayerId) -> Vec<u8> {
    updater.start_updates(world);
    updater.send_update_packets(world, p).expect("the view updates");
    let bytes = world.player_mut(p).out.take();
    world.advance_tick();
    world.sweep();
    bytes
}

/// How many of `p`'s view's ground items, scenery and boundaries there are.
fn held(world: &mut GameWorld, p: PlayerId) -> [usize; 3] {
    let mut o = Out::new();
    world.view_seen(p, &mut o).expect("the view's lists");
    let b = o.as_slice();
    let mut at = 0;
    let mut counts = [0; 7];
    for (k, count) in counts.iter_mut().enumerate() {
        let n = usize::from(b[at]) << 8 | usize::from(b[at + 1]);
        *count = n;
        at += 2 + n * [2, 2, 6, 7, 7, 2, 2][k];
    }
    [counts[2], counts[3], counts[4]]
}

fn distance(world: &GameWorld, p: PlayerId, x: i32, y: i32) -> i32 {
    let q = &world.player(p).mob;
    (x - q.x).abs().max((y - q.y).abs())
}

/// `n` bones nobody owns about (`x`, `y`), a few to a tile, the nearest first.
fn pile(world: &mut GameWorld, x: i32, y: i32, n: usize) -> Vec<ItemId> {
    let mut out = Vec::new();
    'rings: for r in 0..16i32 {
        for dx in -r..=r {
            for dy in -r..=r {
                if dx.abs().max(dy.abs()) != r {
                    continue;
                }
                for _ in 0..2 {
                    if out.len() == n {
                        break 'rings;
                    }
                    let g = world.place_item(BONES, 1, false, None, x + dx, y + dy);
                    world.ground.hold(g);
                    out.push(g);
                }
            }
        }
    }
    out
}

fn shown(world: &GameWorld, p: PlayerId, items: &[ItemId]) -> Vec<ItemId> {
    items.iter().copied().filter(|&g| world.player(p).view.sees_item(g)).collect()
}

/// Every one shown is as near as every one held back.
fn nearest_first(world: &GameWorld, p: PlayerId, items: &[ItemId]) {
    let near = |g: ItemId| {
        let gi = world.ground.get(g);
        distance(world, p, gi.x, gi.y)
    };
    let farthest = items.iter().copied().filter(|&g| world.player(p).view.sees_item(g)).map(near).max();
    let nearest = items.iter().copied().filter(|&g| !world.player(p).view.sees_item(g)).map(near).min();
    if let (Some(f), Some(n)) = (farthest, nearest) {
        assert!(f <= n, "a shown item {f} tiles off, a held one {n}");
    }
}

#[test]
fn a_pile_past_the_list_shows_the_viewers_own_and_the_nearest() {
    let Some((mut world, mut updater)) = world(false) else { return };
    let p = viewer(&mut world, 0, 693, 525, None);
    assert_eq!(world.player(p).profile.max_ground_items, 393);
    tick(&mut world, &mut updater, p);
    let items = pile(&mut world, 693, 525, 700);
    let own: Vec<ItemId> = (0..5).map(|k| world.place_item(BONES, 1, false, Some(p), 693 + 14, 525 - 3 + k)).collect();
    for &g in &own {
        world.ground.hold(g);
    }
    tick(&mut world, &mut updater, p);
    assert_eq!(held(&mut world, p)[0], 393);
    assert_eq!(shown(&world, p, &own), own, "the viewer's own, the farthest, are shown");
    assert_eq!(shown(&world, p, &items).len(), 388);
    nearest_first(&world, p, &items);
    for _ in 0..3 {
        tick(&mut world, &mut updater, p);
        assert_eq!(held(&mut world, p)[0], 393, "settled");
    }
}

#[test]
fn an_item_held_back_is_shown_as_room_frees_and_as_the_viewer_walks() {
    let Some((mut world, mut updater)) = world(false) else { return };
    let p = viewer(&mut world, 0, 693, 525, None);
    let items = pile(&mut world, 693, 525, 600);
    tick(&mut world, &mut updater, p);
    let before = shown(&world, p, &items);
    assert_eq!(before.len(), 393);
    // Ten of the nearest taken: ten of those held back come in.
    for &g in &before[..10] {
        world.unregister_item(g);
    }
    tick(&mut world, &mut updater, p);
    let live: Vec<ItemId> = items.iter().copied().filter(|g| !before[..10].contains(g)).collect();
    assert_eq!(held(&mut world, p)[0], 393);
    assert_eq!(shown(&world, p, &live).len(), 393);
    nearest_first(&world, p, &live);
    // Walking off over a cell's edge: the choice follows the viewer.
    for _ in 0..11 {
        world.player_mut(p).mob.x += 1;
        world.regions.moved_player(&mut world.players, p);
        tick(&mut world, &mut updater, p);
        assert!(held(&mut world, p)[0] <= 393);
    }
    nearest_first(&world, p, &live);
    // Taken down to under the list: every one in range is shown.
    for &g in live.iter().skip(200) {
        world.unregister_item(g);
    }
    tick(&mut world, &mut updater, p);
    let left: Vec<ItemId> = live.iter().copied().take(200).collect();
    let r = world.config.client.view_distance;
    let (px, py) = (world.player(p).mob.x >> 3, world.player(p).mob.y >> 3);
    let in_range = left
        .iter()
        .filter(|&&g| {
            let gi = world.ground.get(g);
            ((gi.x >> 3) - px).abs() <= r && ((gi.y >> 3) - py).abs() <= r
        })
        .count();
    assert!(in_range > 0);
    assert_eq!(shown(&world, p, &left).len(), in_range);
}

#[test]
fn a_view_under_the_lists_sends_what_one_of_no_limits_is_sent() {
    let unlimited = {
        let mut u = ClientProfile::of(235, LoginLimits::NONE, false).expect("235");
        u.max_ground_items = i32::MAX;
        u.max_scenery = i32::MAX;
        u.max_boundaries = i32::MAX;
        u
    };
    let mut takes: Vec<Vec<Vec<u8>>> = Vec::new();
    for profile in [None, Some(unlimited)] {
        let Some((mut world, mut updater)) = world(true) else { return };
        let p = viewer(&mut world, 0, BANK.0, BANK.1, profile);
        let mut out = vec![tick(&mut world, &mut updater, p)];
        let items = pile(&mut world, BANK.0, BANK.1, 380);
        out.push(tick(&mut world, &mut updater, p));
        let before = held(&mut world, p)[0];
        assert!(before >= items.len() && before <= 393, "{before} items in view");
        for &g in items.iter().step_by(7) {
            world.unregister_item(g);
        }
        for k in 0..6 {
            let loc = SceneryLoc { id: FIRE, x: BANK.0 + 3 + k, y: BANK.1 + 9, direction: 0, r#type: 0 };
            world.register_scenery(loc).expect("a fire registers");
            out.push(tick(&mut world, &mut updater, p));
        }
        assert_eq!(held(&mut world, p)[0], before - items.len().div_ceil(7));
        takes.push(out);
    }
    assert_eq!(takes[0], takes[1]);
}

#[test]
fn past_the_scenery_list_the_fires_go_first() {
    let Some((mut world, mut updater)) = world(true) else { return };
    let p = viewer(&mut world, 0, BANK.0, BANK.1, None);
    tick(&mut world, &mut updater, p);
    let map = held(&mut world, p)[1];
    let (cx, cy) = (BANK.0 >> 3, BANK.1 >> 3);
    let mut fires: Vec<ObjectId> = Vec::new();
    let mut tiles = Vec::new();
    for x in (cx - 2) * 8..(cx + 3) * 8 {
        for y in (cy - 2) * 8..(cy + 3) * 8 {
            if world.scenery_changes.scenery_at(&world.regions, x, y).is_none() {
                tiles.push((x, y));
            }
        }
    }
    tiles.sort_by_key(|&(x, y)| (x - BANK.0).abs().max((y - BANK.1).abs()));
    assert!(map + tiles.len() > 1500 + 20, "{map} scenery and {} free tiles", tiles.len());
    for &(x, y) in tiles.iter().rev() {
        let loc = SceneryLoc { id: FIRE, x, y, direction: 0, r#type: 0 };
        let o = world.register_scenery(loc).expect("a fire registers");
        assert!(world.scenery_changes.get(o).temporary());
        fires.push(o);
    }
    tick(&mut world, &mut updater, p);
    assert_eq!(held(&mut world, p)[1], 1500);
    let (shown, hidden): (Vec<ObjectId>, Vec<ObjectId>) = fires.iter().partition(|&&o| seen_object(&mut world, p, o));
    assert_eq!(shown.len(), 1500 - map, "every map scenery is kept");
    let d = |world: &GameWorld, o: ObjectId| {
        let w = world.scenery_changes.get(o);
        distance(world, p, w.x(), w.y())
    };
    let farthest = shown.iter().map(|&o| d(&world, o)).max().expect("fires shown");
    let nearest = hidden.iter().map(|&o| d(&world, o)).min().expect("fires held");
    assert!(farthest <= nearest, "a fire shown {farthest} tiles off, one held {nearest}");
    // Fires going out free room for those held back.
    for &o in &shown[..30] {
        world.unregister_scenery(o).expect("a fire goes out");
    }
    tick(&mut world, &mut updater, p);
    assert_eq!(held(&mut world, p)[1], 1500);
}

/// Whether `p`'s view holds the scenery `o`, by its tile and id.
fn seen_object(world: &mut GameWorld, p: PlayerId, o: ObjectId) -> bool {
    let mut out = Out::new();
    world.view_seen(p, &mut out).expect("the view's lists");
    let b = out.as_slice();
    let w = world.scenery_changes.get(o);
    let u16 = |at: usize| i32::from(b[at]) << 8 | i32::from(b[at + 1]);
    let mut at = 0;
    for k in 0..4 {
        let n = u16(at) as usize;
        at += 2;
        if k == 3 {
            return (0..n).any(|e| {
                let q = at + e * 7;
                u16(q) == w.x() && u16(q + 2) == w.y() && u16(q + 4) == w.id()
            });
        }
        at += n * [2, 2, 6][k];
    }
    false
}
