//! A populated world with no player against the Java server's own: tests/vectors/WorldVectors.java ran each script on
//! `fastrsc.server.model.GameWorld` and wrote what happened; the same script runs here, and every line is compared.
//! NPCs are killed, unregistered, respawned and registered into freed indices, ground items taken, dropped and
//! respawned, NPC stats restored; the region lists' orders, the removal log and the digest are read between.

mod support;

use fastrsc_server::digest;
use fastrsc_server::model::regions::region_of;
use fastrsc_server::model::{GameWorld, NpcId};
use fastrsc_server::not_built::Mode;
use fastrsc_server::npc::npc_stat_restore::{self, NpcStatRestore};
use fastrsc_world::spawn::NpcLoc;
use std::rc::Rc;
use support::Out;

fn build(conf: &str, out: &Out) -> Option<GameWorld> {
    let mut world = support::world(conf, out)?;
    world.stat_restore = Some(NpcStatRestore::new(world.npcs.len(), world.game_time()));
    world.populate().expect("the world populates");
    // The Java world's `resetCombat` does nothing until a server sets it; here it is a seam, contained.
    world.not_built = Mode::Contain;
    Some(world)
}

fn tick(world: &mut GameWorld) {
    world.run_non_player_events().expect("contained");
    npc_stat_restore::process(world);
    world.events.cleanup();
    world.advance_tick();
}

fn npc(world: &GameWorld, s: &str) -> Option<NpcId> {
    world.npcs.get(s.parse::<usize>().unwrap()).copied().flatten()
}

fn int(s: &str) -> i32 {
    s.parse().unwrap()
}

fn exec(world: &mut GameWorld, out: &Out, a: &[&str]) {
    let say = |line: String| out.borrow_mut().push(line);
    match a[0] {
        "tick" => tick(world),
        "ticks" => {
            for _ in 0..int(a[1]) {
                tick(world);
            }
        }
        "kill" => {
            if let Some(n) = npc(world, a[1]) {
                world.remove_npc(n).expect("contained");
            }
        }
        "unreg" => {
            if let Some(n) = npc(world, a[1]) {
                world.unregister_npc(n).expect("an NPC of the list");
            }
        }
        "spawn" => {
            let (x, y) = (int(a[2]), int(a[3]));
            let n = world
                .register_npc(NpcLoc {
                    id: int(a[1]),
                    start_x: x,
                    start_y: y,
                    min_x: x - 2,
                    max_x: x + 2,
                    min_y: y - 2,
                    max_y: y + 2,
                })
                .expect("a free index");
            say(format!("spawn {}", world.npc(n).index));
        }
        "now" => match npc(world, a[1]) {
            None => say(format!("now {} none", a[1])),
            Some(n) => {
                let did = world.respawn_now(n).expect("an NPC of the list has its index");
                say(format!("now {} {did}", a[1]));
            }
        },
        "level" => {
            if let Some(n) = npc(world, a[1]) {
                world.npc_mut(n).level[a[2].parse::<usize>().unwrap()] = int(a[3]);
            }
        }
        "resync" => {
            if let Some(n) = npc(world, a[1]) {
                let now = world.game_time();
                let mut restore = world.stat_restore.take().unwrap();
                restore.resync_stat(world.npc(n), now);
                world.stat_restore = Some(restore);
            }
        }
        "take" => {
            let l = world.ground.at(int(a[1]), int(a[2]));
            let k: usize = a[3].parse().unwrap();
            if k >= l.len() {
                say("take none".to_string());
            } else {
                let g = l[k];
                world.unregister_item(g);
                let item = world.ground.get(g);
                say(format!("take {} {} {}", item.id, item.amount, item.removed));
            }
        }
        "drop" => {
            world.drop_item(int(a[1]), int(a[2]), false, None, int(a[3]), int(a[4]), false, a[5].parse().unwrap());
        }
        "npc" => match npc(world, a[1]) {
            None => say(format!("npc {} none", a[1])),
            Some(id) => {
                let n = world.npc(id);
                let mut line = format!(
                    "npc {} index={} id={} at={},{} removed={} respawn={} idle={} level=",
                    a[1],
                    n.index,
                    n.id,
                    n.mob.x,
                    n.mob.y,
                    n.mob.removed,
                    world.respawn_ticks(id),
                    world.stat_restore.as_ref().unwrap().idle(n)
                );
                for i in 0..5 {
                    line.push_str(&format!("{}/{}{}", n.level[i], n.max_level[i], if i < 4 { "," } else { "" }));
                }
                say(line);
            }
        },
        "region" => {
            let r = region_of(int(a[1]), int(a[2]));
            let mut line = format!("region {r} npcs");
            let mut at = world.regions.first_npc(r);
            while let Some(n) = at {
                line.push_str(&format!(" {}", world.npc(n).index));
                at = world.npc(n).region_next();
            }
            line.push_str(" items");
            let cells = world.regions.item_cells(r);
            let times = world.regions.item_times(r);
            for (i, g) in world.regions.items(r).iter().enumerate() {
                let g = world.ground.get(*g);
                line.push_str(&format!(
                    " {}@{},{}*{}#{}/{:x}/{}",
                    g.id, g.x, g.y, g.amount, g.placed, cells[i], times[i]
                ));
            }
            line.push_str(&format!(" placed {}", world.regions.items_placed(r)));
            say(line);
        }
        "removals" => {
            let n = world.regions.item_removals();
            let mut line = format!("removals {n}");
            for k in (n - 4).max(0)..n {
                let g = world.ground.get(world.regions.removed_item(k).expect("kept"));
                line.push_str(&format!(
                    " {}@{},{}/{:x}",
                    g.id,
                    g.x,
                    g.y,
                    world.regions.removed_item_cell(k).expect("kept")
                ));
            }
            say(line);
        }
        "digest" => {
            let mut line = format!("digest {}", world.tick());
            for v in digest::compute_of(world, &[], &[]) {
                line.push_str(&format!(" {v:x}"));
            }
            say(line);
        }
        "dump" => say(format!("dump {}", support::common::sha256(digest::dump_of(world, &[], &[]).as_bytes()))),
        other => panic!("no such operation: {other}"),
    }
}

fn replay(name: &str, script: &str, expected: &str) {
    let out: Out = Rc::default();
    let mut world = None;
    for line in script.lines() {
        out.borrow_mut().push(format!("> {line}"));
        let a: Vec<&str> = line.split(' ').collect();
        if a[0] == "world" {
            let Some(w) = build(a[1], &out) else { return };
            world = Some(w);
        } else {
            exec(world.as_mut().expect("a world first"), &out, &a);
        }
    }
    // The seam the Java world does not have.
    out.borrow_mut().retain(|l| l != "log NOT BUILT, contained: the event Remove Combat Event of the world failed: Mob.resetCombatEvent: combat is not built");
    support::same(name, expected, &out.borrow());
}

#[test]
fn uranium_runs_as_the_java_world() {
    replay("world-uranium", include_str!("vectors/world-uranium.script"), include_str!("vectors/world-uranium.txt"));
}

#[test]
fn rsccabbage_runs_as_the_java_world() {
    replay(
        "world-rsccabbage",
        include_str!("vectors/world-rsccabbage.script"),
        include_str!("vectors/world-rsccabbage.txt"),
    );
}
