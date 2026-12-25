//! `RegistryAddressingTest`.

use std::collections::BTreeSet;

use fastrsc_nav::transport::{Transport, downcast};
use fastrsc_nav::transports::all_transports;
use fastrsc_nav::transports::flame_walls::{self, FlameWalls};
use fastrsc_nav::transports::spec::transport_def::TransportDef;
use fastrsc_nav::transports::special_crossings::{self, SpecialCrossings};
use fastrsc_nav::transports::vines::Vines;
use fastrsc_nav::transports::wall_object_transport::WallObjectTransport;
use fastrsc_nav::transports::webs::{self, Webs};

use crate::real_defs;

/// the web constant covers every arm, and each arm names its web's tile
#[test]
fn the_placement_id_covers_every_arm() {
    let env = real_defs::server_data();
    let declared = webs::all(env);
    for t in &declared {
        assert_eq!(
            Webs::WEB.name(),
            t.cost_override_key(),
            "an arm must be addressable by its constant, not only by its own name: {}",
            t.name()
        );
        let b = t.boundary().expect("a web is a boundary");
        let tile = format!("{}_{}", b.x, b.y);
        assert!(t.name().starts_with(&format!("WEB@{tile}#")), "named by its web's tile: {}", t.name());
    }
    let arms = declared.iter().filter(|t| t.name().starts_with("WEB@304_300#")).count();
    assert_eq!(
        4, arms,
        "the web at (304,300) is a diagonal web with walkable flanks on BOTH axes (every other diagonal web is walled \
         on one), so it opens four crossings, not two"
    );
}

/// webs and vines are the same mechanic, differing only in id
#[test]
fn webs_and_vines_share_the_mechanic() {
    assert_eq!(
        (*Webs::WEB.spec()).type_id(),
        (*Vines::VINE.spec()).type_id(),
        "webs and vines must be one mechanic, not two parallel implementations"
    );
}

/// a wall transport's placement id survives the post-assembly edge rebuild
#[test]
fn placement_survives_the_edge_rebuild() {
    let env = real_defs::server_data();
    // The registry rebuilds every wall transport after expansion; a rebuild that drops the placement leaves the wall
    // addressable only by its own name.
    for t in flame_walls::all(env) {
        let w = downcast::<WallObjectTransport>(t.as_ref()).expect("a flame wall is a wall object transport");
        let before = w.cost_override_key();
        assert_eq!(FlameWalls::FLAME_WALL.name(), before, "declared: {before}");
        assert_eq!(
            before,
            w.with_edge_from(env.boundary_locs()).cost_override_key(),
            "withEdgeFrom dropped the placement of {}",
            w.name()
        );
        assert_eq!(
            before,
            w.with_walkable_entries(env.collision_map()).cost_override_key(),
            "withWalkableEntries dropped the placement of {}",
            w.name()
        );
    }
}

/// the Al Kharid border constant prices all four of its arms
#[test]
fn the_border_is_one_placement() {
    let border = special_crossings::all(real_defs::server_data())
        .iter()
        .filter(|t| t.cost_override_key() == SpecialCrossings::AL_KHARID_BORDER.name())
        .count();
    assert_eq!(4, border, "the border constant must price all four of its arms, as its key always did");
}

/// every transport the engine loads is declared by a registry constant
#[test]
fn every_loaded_transport_is_declared() {
    let ids: BTreeSet<&str> = all_transports::all_defs().iter().map(|d| d.name()).collect();
    let loaded = all_transports::default_registry(real_defs::server_data());
    let mut orphans = Vec::new();
    for t in loaded.iter() {
        if !ids.contains(t.cost_override_key().as_str()) {
            orphans.push(format!("{} -> {}", t.name(), t.cost_override_key()));
        }
    }
    println!("REGISTRY loaded={} declaredIds={} orphans={}", loaded.len(), ids.len(), orphans.len());
    assert!(orphans.is_empty(), "transports no registry declares: [{}]", orphans.join(", "));
}

#[test]
fn a_wall_teleport_fires_from_its_entry() {
    for t in flame_walls::all(real_defs::server_data()) {
        assert!(t.landing_depends_on_entry(), "{}", t.name());
    }
}
