//! `ServerDataSnapshotTest`: a snapshot reads back as the same world.
//!
//! Java's test goes on to compare 60 estimates and plans of the two worlds' engines; Rust's engine has no `estimate`
//! or `plan` yet, so that part waits for them.

use std::time::Instant;

use fastrsc_game_data::server_conf::ServerConf;
use fastrsc_game_data::server_data_snapshot;
use fastrsc_java::zip;
use fastrsc_nav::cache::NavCaches;
use fastrsc_nav::pathfinder::Pathfinder;

use crate::real_defs;

#[test]
fn a_snapshot_reads_back_as_the_same_world() {
    let loaded = real_defs::server_data();
    let bytes = server_data_snapshot::write(&ServerConf::resolve().expect("conf"), loaded).expect("the snapshot");
    let t0 = Instant::now();
    let read = server_data_snapshot::read(&bytes).expect("read back");
    let read_ms = t0.elapsed().as_millis();
    let gz = zip::gzip(6, &bytes);
    println!("snapshot: {} KB, {} KB gzipped, read in {read_ms} ms", bytes.len() >> 10, gz.len() >> 10);

    let a = loaded.collision_map().planes();
    let b = read.collision_map().planes();
    assert_eq!(a.flags, b.flags);
    assert_eq!(a.object_flags, b.object_flags);
    assert_eq!(a.projectile_allowed, b.projectile_allowed);
    assert_eq!(a.components, b.components);
    assert_eq!(a.component_count, b.component_count);
    assert_eq!(a.static_steps, b.static_steps);
    assert_eq!(a.ground_texture, b.ground_texture);
    assert_eq!(a.ground_overlay, b.ground_overlay);
    assert_eq!(a.roof_texture, b.roof_texture);
    assert_eq!(
        loaded.collision_map().static_loc_index().scenery_count(),
        read.collision_map().static_loc_index().scenery_count()
    );

    assert_eq!(loaded.world().name(), read.world().name());
    assert_eq!(loaded.world().db_name(), read.world().db_name());
    assert_eq!(loaded.world().features(), read.world().features());
    assert_eq!(loaded.world().rules(), read.world().rules());
    assert_eq!(loaded.item_defs().size(), read.item_defs().size());
    for id in 0..loaded.item_defs().size() {
        assert_eq!(loaded.item(id), read.item(id), "item {id}");
        assert_eq!(loaded.heal_for(id), read.heal_for(id), "heal {id}");
        assert_eq!(loaded.cooking(id), read.cooking(id), "cooking {id}");
        assert_eq!(loaded.smelting(id), read.smelting(id), "smelting {id}");
        assert_eq!(loaded.smithing(id), read.smithing(id), "smithing {id}");
    }
    assert_eq!(loaded.npc_defs().size(), read.npc_defs().size());
    for id in 0..loaded.npc_defs().size() {
        assert_eq!(loaded.npc(id), read.npc(id), "npc {id}");
        assert_eq!(loaded.npc_defs().is_aggressive(id), read.npc_defs().is_aggressive(id), "npc {id}");
    }
    for id in 0..1300 {
        assert_eq!(loaded.object(id), read.object(id), "object {id}");
        assert_eq!(loaded.door_defs().get(id), read.door_defs().get(id), "door {id}");
        assert_eq!(loaded.mining(id), read.mining(id), "mining {id}");
        assert_eq!(loaded.woodcutting(id), read.woodcutting(id), "woodcutting {id}");
        assert_eq!(loaded.fishing(id, 0), read.fishing(id, 0), "fishing {id}");
        assert_eq!(loaded.fishing(id, 1), read.fishing(id, 1), "fishing {id}");
        assert_eq!(loaded.runecraft(id), read.runecraft(id), "runecraft {id}");
    }
    assert_eq!(loaded.scenery_locs(), read.scenery_locs());
    assert_eq!(loaded.boundary_locs(), read.boundary_locs());
    assert_eq!(loaded.npc_locs(), read.npc_locs());
    assert_eq!(loaded.ground_item_locs(), read.ground_item_locs());
    assert_eq!(loaded.npc_spawns(), read.npc_spawns());
    assert_eq!(loaded.object_tele_points(), read.object_tele_points());

    let from_load = Pathfinder::load(loaded, NavCaches::none()).expect("the pathfinder");
    let from_snapshot = Pathfinder::load(&read, NavCaches::none()).expect("the pathfinder");
    assert_eq!(from_load.transports().len(), from_snapshot.transports().len());
    for (a, b) in from_load.transports().iter().zip(from_snapshot.transports().iter()) {
        assert_eq!(a.name(), b.name());
    }
}
