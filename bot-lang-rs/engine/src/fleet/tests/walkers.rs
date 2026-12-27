//! The walker linked in (`walker::native`, the hosted engine's) and the walker's module in its sandbox
//! (`walker::wasm`, the self-hosted engine's) under the same scripts on the same map: a bot routing to tile after tile
//! through a wall's one gap, asking what it reaches, the free tile beside it and the nearest ground item, walking and
//! taking, sends the same commands tick by tick with either; and each of the walker's answers a realm reads once is
//! the same. The module is Gradle's build of the walker (`FASTRSC_WALK_WASM`); without it the test fails.

use super::*;
use crate::walker::Walk;
use crate::walker::native::Native;
use crate::walker::step::{MobReach, ReachedMob};
use crate::walker::wasm::{Module, Wasm};

/// A 64 by 64 map, a wall down x = 32 but for a gap at y = 50, a chest of a bank at (40, 40).
fn input() -> bot_inputs::Input {
    let (w, h) = (64u32, 64u32);
    let n = (w * h) as usize;
    let mut steps = vec![0u8; n];
    for y in 0..h as i32 {
        for x in 0..w as i32 {
            for d in 0..8 {
                let (nx, ny) = (x + crate::walker::world::DX[d], y + crate::walker::world::DY[d]);
                let across = (x < 32) != (nx < 32) && y != 50 && ny != 50;
                if nx >= 0 && ny >= 0 && nx < w as i32 && ny < h as i32 && !across {
                    steps[(y as u32 * w + x as u32) as usize] |= 1 << d;
                }
            }
        }
    }
    bot_inputs::Input {
        width: w,
        height: h,
        floor_height: h,
        steps: steps.clone(),
        reach: steps.repeat(3),
        mask: vec![0; n],
        loc_mask: vec![0; n],
        banks: vec![(40, 40)],
        openers: vec![bot_inputs::Opener { chest: Some((40, 40)), staff: Vec::new() }],
        ..Default::default()
    }
}

fn realm_of(walk: Box<dyn Walk>) -> &'static Realm<'static> {
    let defs = Defs::load(include_str!("../../../../../web/frontend/src/lab/bots/gamedata/defs.ts"), false);
    let place = Placement::parse("version\t3\nrules\t640\t1\t0\t0\t0\t120\t648\t500\t1\t0\n").expect("a placement");
    Box::leak(Box::new(Realm::new(walk, defs, place)))
}

fn native() -> Box<dyn Walk> {
    Box::new(Native::new(Box::leak(Box::new(walk::World::load(input(), 16)))))
}

fn module() -> Box<dyn Walk> {
    Box::new(Wasm::of_input(Module::of_test(), &input().write()).expect("the module's world"))
}

const ROUTER: &str = r#"const xs = [40, 5, 60, 20, 33, 45, 31];
const ys = [40, 50, 3, 20, 10, 55, 49];
let n = 0;
export function onTick(): Action {
    n = n + 1;
    const k = Math.floor(n / 5) % xs.length;
    const x = xs[k];
    const y = ys[k];
    if (n % 3 === 0) {
        const s = bot.route(x, y);
        let said = s === undefined ? "none" : s.kind;
        if (s !== undefined && s.kind === "walk") {
            let sum = 0;
            for (const t of s.tiles) {
                sum = (sum * 31 + t.x * 64 + t.y) % 1000003;
            }
            said += " " + s.tiles.length + " " + sum + " " + s.x + "," + s.y;
        }
        said += bot.reachable(x, y) ? " r" : " u";
        const f = bot.freeTileBeside;
        said += f === undefined ? " -" : " " + f.x + "," + f.y;
        const g = bot.nearestGroundItem([ItemId.COINS, ItemId.BONES]);
        said += g === undefined ? " g-" : " g" + g.x + "," + g.y;
        return bot.packet.chat(said);
    }
    if (n % 3 === 1) {
        const g = bot.nearestGroundItem([ItemId.COINS, ItemId.BONES]);
        if (g !== undefined) {
            return bot.take(g);
        }
    }
    return bot.walkTo(x, y);
}
"#;

/// Each tick's commands of the router on `realm`, the bot stepping along a path of its own across the map.
fn routed(realm: &'static Realm<'static>) -> Vec<Vec<Vec<u8>>> {
    let (sent, _) = sent_each(
        realm,
        ROUTER,
        150,
        |_| Vec::new(),
        |n, m| {
            let (x, y) = ((5 + n * 3 % 55) as u16, (5 + n * 7 % 50) as u16);
            if let Some(me) = m.players.get_mut(&1) {
                (me.x, me.y) = (x, y);
            }
            m.ground.insert(1, crate::link::world::Ground { id: 10, x: 20, y: 30, amount: 1, ..Default::default() });
            m.ground.insert(2, crate::link::world::Ground { id: 20, x: 45, y: 12, amount: 1, ..Default::default() });
        },
    );
    sent
}

#[test]
fn the_walker_linked_in_and_its_module_send_the_same_commands() {
    let (a, b) = (routed(realm_of(native())), routed(realm_of(module())));
    let walks = a.iter().flatten().filter(|c| c.first() == Some(&Command::WALK)).count();
    assert!(walks > 20, "the router walks: {walks} walks of {:?}", a);
    for (t, (x, y)) in a.iter().zip(&b).enumerate() {
        assert_eq!(x, y, "tick {}: the linked walker's commands, then the module's", t + 2);
    }
    assert_eq!(a.len(), b.len());
}

#[test]
fn the_walker_linked_in_and_its_module_answer_a_realm_alike() {
    let (mut a, mut b) = (native(), module());
    assert_eq!(a.map(), b.map(), "the map");
    assert_eq!(a.map_components(), b.map_components());
    let doors = crate::walker::Doors { walls: vec![2, 3], gates: vec![(60, 2, 1)] };
    let npcs = crate::walker::Npcs::none();
    a.rules(&doors, &npcs);
    b.rules(&doors, &npcs);
    let (mut sa, mut sb) = (a.scratch(), b.scratch());
    for (x, y) in [(0, 0), (10, 10), (31, 49), (33, 50), (63, 63), (20, 40)] {
        assert_eq!(a.fire_lines(x, y, 5), b.fire_lines(x, y, 5), "lines of fire from ({x}, {y})");
        assert_eq!(a.bank_at(x, y), b.bank_at(x, y));
        assert_eq!(a.in_bank_area(x, y), b.in_bank_area(x, y));
        let t = y * 64 + x;
        assert_eq!(a.component(t), b.component(t));
        for (tx, ty) in [(40, 40), (31, 10), (33, 10), (5, 60)] {
            assert_eq!(a.line(x, y, tx, ty), b.line(x, y, tx, ty));
            assert_eq!(
                a.reachable(&mut sa, t, tx, ty, 40),
                b.reachable(&mut sb, t, tx, ty, 40),
                "({x}, {y}) to ({tx}, {ty})"
            );
            assert_eq!(a.work(&sa), b.work(&sb), "the work counted");
        }
        let mobs: Vec<ReachedMob> =
            [(x + 3, y + 1), (40, 40), (33, 49)]
                .into_iter()
                .flat_map(|(mx, my)| {
                    [MobReach::Melee, MobReach::Line { radius: 4, square: false, both: false }]
                        .map(|reach| ReachedMob { x: mx.min(63) as u16, y: my.min(63) as u16, reach })
                })
                .collect();
        let (mut ra, mut rb) = (Vec::new(), Vec::new());
        a.reached_mobs(&mut sa, t, &mobs, 30, true, &mut ra);
        b.reached_mobs(&mut sb, t, &mobs, 30, true, &mut rb);
        assert_eq!(ra, rb, "the mobs reached from ({x}, {y})");
        assert_eq!(a.reached_mobs_most(&mobs, 30, true), b.reached_mobs_most(&mobs, 30, true));
    }
    let (mut ka, mut kb) = (a.keys(), b.keys());
    let (pa, pb) = (a.plan_key(&mut ka, &[], &[(10, 5)]), b.plan_key(&mut kb, &[], &[(10, 5)]));
    let (qa, qb) = (a.profile(&ka, &pa).expect("a profile"), b.profile(&kb, &pb).expect("a profile"));
    assert!(a.same_profile(&qa, &qa) && b.same_profile(&qb, &qb));
    assert_eq!(a.refuses(&qa), b.refuses(&qb));
    assert!(pb.clone() == pb && pa.clone() == pa, "a key is its clone");
}

/// A step of a new navigator toward (x, y) from (10, 10), with profile `p`.
fn stepped(
    w: &dyn Walk,
    n: &mut crate::walker::Nav,
    s: &mut crate::walker::Scratch,
    p: &crate::walker::Profile,
    x: u32,
    y: u32,
) -> crate::walker::step::Commands {
    let mut view = bot_view::View::default();
    (view.x, view.y) = (10, 10);
    let mut out = crate::walker::step::Commands::default();
    n.allow(10_000_000);
    w.step(n, s, p, 1, &view, &[y * 64 + x], &mut out);
    out
}

/// A call that traps leaves the module where it stopped, its answer buffer held here (`Wasm::trap`): the walker starts
/// the module afresh for the next call, and what was made before the trap (a scratch, keys, a key, a profile, a
/// navigator) is made again there as it was asked for, a navigator as a new one. After the trap the module answers as
/// the walker linked in.
#[test]
fn after_a_trap_the_module_starts_afresh_and_answers_as_the_walker_linked_in() {
    let doors = crate::walker::Doors { walls: vec![2, 3], gates: vec![(60, 2, 1)] };
    let npcs = crate::walker::Npcs::none();
    let mut a = native();
    a.rules(&doors, &npcs);
    let mut b = Wasm::of_input(Module::of_test(), &input().write()).expect("the module's world");
    b.rules(&doors, &npcs);
    let (mut sa, mut sb) = (a.scratch(), b.scratch());
    let (mut ka, mut kb) = (a.keys(), b.keys());
    let (pa, pb) = (a.plan_key(&mut ka, &[], &[(10, 5)]), b.plan_key(&mut kb, &[], &[(10, 5)]));
    let (qa, qb) = (a.profile(&ka, &pa).expect("a profile"), b.profile(&kb, &pb).expect("a profile"));
    let mut nb = b.navigator();
    assert_eq!(stepped(&*a, &mut a.navigator(), &mut sa, &qa, 40, 40), stepped(&b, &mut nb, &mut sb, &qb, 40, 40));

    assert!(b.trap().is_err(), "the call traps");

    for (x, y) in [(10, 10), (31, 49), (33, 50)] {
        assert_eq!(a.fire_lines(x, y, 5), b.fire_lines(x, y, 5), "lines of fire from ({x}, {y})");
        let t = y * 64 + x;
        assert_eq!(a.reachable(&mut sa, t, 40, 40, 40), b.reachable(&mut sb, t, 40, 40, 40), "({x}, {y}) to (40, 40)");
        let mobs = [ReachedMob { x: 40, y: 40, reach: MobReach::Melee }];
        let (mut ra, mut rb) = (Vec::new(), Vec::new());
        a.reached_mobs(&mut sa, t, &mobs, 30, true, &mut ra);
        b.reached_mobs(&mut sb, t, &mobs, 30, true, &mut rb);
        assert_eq!(ra, rb, "the mobs reached from ({x}, {y})");
    }
    let pb2 = b.plan_key(&mut kb, &[], &[(10, 5)]);
    assert!(pb2 == pb, "a key made after the trap is the one made before");
    let qb2 = b.profile(&kb, &pb).expect("a profile of the key made before the trap");
    assert!(b.same_profile(&qb, &qb2), "the profile made before the trap is the one made after");
    assert_eq!(a.refuses(&qa), b.refuses(&qb));
    let fresh = stepped(&*a, &mut a.navigator(), &mut sa, &qa, 5, 50);
    assert_eq!(fresh, stepped(&b, &mut nb, &mut sb, &qb, 5, 50), "the navigator made before the trap, as a new one");
    assert_eq!(fresh, stepped(&b, &mut b.navigator(), &mut sb, &qb, 5, 50), "a navigator made after it");
}
